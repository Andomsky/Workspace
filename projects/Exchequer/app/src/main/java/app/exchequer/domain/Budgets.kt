package app.exchequer.domain

import app.exchequer.data.Account
import app.exchequer.data.Budget
import app.exchequer.data.BudgetCategory
import app.exchequer.data.BudgetRule
import app.exchequer.data.Category
import app.exchequer.data.CategoryKind
import app.exchequer.data.Cycle
import app.exchequer.data.Operation
import java.time.LocalDate
import java.time.temporal.ChronoUnit

/** Условия бюджета вместе с категориями. */
data class Rule(val rule: BudgetRule, val included: Set<Long>, val excluded: Set<Long>)

data class BudgetPlan(val budget: Budget, val rules: List<Rule>) {
    /** Условия на дату: последние, что начали действовать не позже неё, а до самых первых: первые. */
    fun ruleAt(date: LocalDate): Rule = rules.lastOrNull { it.rule.validFrom <= date } ?: rules.first()

    fun runsAt(date: LocalDate): Boolean =
        !budget.archived && date >= budget.startDate && (budget.endDate == null || date <= budget.endDate) &&
            ruleAt(date).rule.active
}

/** Один виток бюджета: день, неделя, расчётный период, год или свои N дней. */
data class CycleState(
    val range: DateRange,
    val rule: Rule,
    /** Остаток (или перерасход со знаком минус), пришедший из прошлых витков. */
    val carryIn: Long,
    val spent: Long,
) {
    val limit: Long get() = rule.rule.amount + carryIn
    val left: Long get() = limit - spent
}

/** Бюджет на экране: текущий виток крупно и всё за расчётный период мелко. */
data class BudgetView(
    val plan: BudgetPlan,
    val cycle: CycleState,
    val categories: Set<Long>,
    val periodSpent: Long,
    val periodLimit: Long,
) {
    val budget: Budget get() = plan.budget
    val rule: BudgetRule get() = cycle.rule.rule
}

/** Быстрые суммы расходов по категориям за любой отрезок дат. */
class SpendIndex(operations: List<Operation>, accounts: Map<Long, Account>) {
    private class Series(val days: LongArray, val upTo: LongArray)

    private val series: Map<Pair<String, Long>, Series> = operations
        .filter { it.isSpending && it.categoryId != null && it.accountId in accounts }
        .groupBy { accounts.getValue(it.accountId).currency to it.categoryId!! }
        .mapValues { (_, ops) ->
            val perDay = ops.groupBy { it.date.toEpochDay() }.mapValues { e -> e.value.sumOf { it.amount } }.toSortedMap()
            var total = 0L
            Series(perDay.keys.toLongArray(), LongArray(perDay.size)).also { s ->
                perDay.values.forEachIndexed { i, sum -> total += sum; s.upTo[i] = total }
            }
        }

    fun sum(currency: String, categories: Collection<Long>, range: DateRange): Long {
        val from = range.start.toEpochDay()
        val to = range.end.toEpochDay()
        return categories.sumOf { id ->
            series[currency to id]?.let { it.before(to + 1) - it.before(from) } ?: 0L
        }
    }

    private fun Series.before(day: Long): Long {
        val i = days.binarySearch(day).let { if (it >= 0) it else -it - 1 }
        return if (i == 0) 0 else upTo[i - 1]
    }
}

class BudgetEngine(
    budgets: List<Budget>,
    rules: List<BudgetRule>,
    links: List<BudgetCategory>,
    categories: List<Category>,
    private val billing: Billing,
    private val spend: SpendIndex,
    private val today: LocalDate,
) {
    private val expenseCategories = categories.filter { it.kind == CategoryKind.EXPENSE }.map { it.id }.toSet()

    val plans: List<BudgetPlan> = run {
        val linksByRule = links.groupBy { it.ruleId }
        val rulesByBudget = rules.groupBy { it.budgetId }
        budgets.mapNotNull { budget ->
            val own = rulesByBudget[budget.id]?.sortedWith(compareBy({ it.validFrom }, { it.id })) ?: return@mapNotNull null
            BudgetPlan(budget, own.map { rule ->
                val (out, included) = linksByRule[rule.id].orEmpty().partition { it.excluded }
                Rule(rule, included.map { it.categoryId }.toSet(), out.map { it.categoryId }.toSet())
            })
        }
    }

    /** Категории без бюджета: ни в одном работающем на эту дату бюджете не отмечены явно. */
    fun unassigned(date: LocalDate, except: Long? = null): Set<Long> {
        val taken = plans.filter { it.budget.id != except && it.runsAt(date) }.flatMap { it.ruleAt(date).included }
        return expenseCategories - taken.toSet()
    }

    fun categoriesOf(plan: BudgetPlan, rule: Rule, date: LocalDate): Set<Long> =
        if (!rule.rule.allUnselected) rule.included
        else rule.included + (unassigned(date, plan.budget.id) - rule.excluded)

    private fun cycleRange(plan: BudgetPlan, rule: BudgetRule, date: LocalDate): DateRange = when (rule.cycle) {
        Cycle.DAY -> DateRange(date, date)
        Cycle.WEEK -> weekOf(date)
        Cycle.MONTH -> billing.containing(date)
        Cycle.YEAR -> {
            val start = plan.budget.startDate
            val year = Math.floorDiv(billing.between(start, date), PERIODS_IN_YEAR) * PERIODS_IN_YEAR
            DateRange(billing.shifted(start, year).start, billing.shifted(start, year + PERIODS_IN_YEAR - 1).end)
        }
        Cycle.CUSTOM -> {
            val length = rule.customDays.coerceAtLeast(1).toLong()
            val k = Math.floorDiv(ChronoUnit.DAYS.between(plan.budget.startDate, date), length)
            val start = plan.budget.startDate.plusDays(k * length)
            DateRange(start, start.plusDays(length - 1))
        }
    }

    private fun sameCycle(a: BudgetRule, b: BudgetRule) =
        a.cycle == b.cycle && (a.cycle != Cycle.CUSTOM || a.customDays == b.customDays)

    /**
     * Виток, начинающийся с даты [from], и условия, по которым он считается. Новые условия с тем же
     * периодом действуют на весь текущий виток, а смена периода обрывает старый виток накануне.
     */
    private fun cycleFrom(plan: BudgetPlan, from: LocalDate): Pair<DateRange, Rule> {
        var rule = plan.ruleAt(from)
        val natural = cycleRange(plan, rule.rule, from)
        var end = natural.end
        for (later in plan.rules) {
            if (later.rule.validFrom <= from || later.rule.validFrom > end) continue
            if (sameCycle(rule.rule, later.rule)) {
                rule = later
            } else {
                end = later.rule.validFrom.minusDays(1)
                break
            }
        }
        return DateRange(from, end) to rule
    }

    /** Все витки бюджета от начала до того, в который попадает [until]. */
    fun cycles(plan: BudgetPlan, until: LocalDate): List<CycleState> = buildList {
        val last = plan.budget.endDate?.let { minOf(it, until) } ?: until
        var date = plan.budget.startDate
        while (date <= last) {
            val (range, rule) = cycleFrom(plan, date)
            val counted = plan.budget.endDate?.let { DateRange(range.start, minOf(range.end, it)) } ?: range
            val previous = lastOrNull()
            val carry = previous?.takeIf {
                rule.rule.carryOver && it.rule.rule.carryOver && rule.rule.active && it.rule.rule.active &&
                    sameCycle(rule.rule, it.rule.rule)
            }?.left ?: 0
            val ids = categoriesOf(plan, rule, minOf(range.end, maxOf(today, range.start)))
            add(CycleState(range, rule, carry, spend.sum(plan.budget.currency, ids, counted)))
            date = range.end.plusDays(1)
        }
    }

    /** Как бюджет выглядит в расчётном периоде [period]. null: в этом периоде он не действовал. */
    fun view(plan: BudgetPlan, period: DateRange): BudgetView? {
        val budget = plan.budget
        val alive = period.intersect(DateRange(budget.startDate, budget.endDate ?: LocalDate.MAX)) ?: return null
        val at = if (today in alive) today else alive.end
        if (budget.archived || !plan.ruleAt(at).rule.active) return null

        val cycles = cycles(plan, at)
        val cycle = cycles.last()
        val rule = cycle.rule.rule
        val ids = categoriesOf(plan, cycle.rule, at)
        val spent = spend.sum(budget.currency, ids, alive)
        val carryAtStart = carryInto(plan, cycles.first { alive.start in it.range }, alive.start)
        val limit = when (rule.cycle) {
            Cycle.MONTH -> cycle.limit
            Cycle.YEAR -> {
                val before = if (cycle.range.start < alive.start) {
                    spend.sum(budget.currency, ids, DateRange(maxOf(cycle.range.start, budget.startDate), alive.start.minusDays(1)))
                } else {
                    0
                }
                val periodsLeft = billing.between(alive.start, cycle.range.end) + 1
                divideRounded(cycle.limit - before, periodsLeft.toLong())
            }
            else -> alive.dates().map { plan.ruleAt(it).rule }
                .groupingBy { it }.eachCount().entries
                .sumOf { (r, days) -> perDays(r, days) } + carryAtStart
        }
        return BudgetView(plan, cycle, ids, spent, limit)
    }

    /**
     * Сколько перешло на начало расчётного периода. Неделя может начаться раньше него,
     * тогда к переносу добавляется всё, что не потрачено за её дни до этой даты.
     */
    private fun carryInto(plan: BudgetPlan, first: CycleState, date: LocalDate): Long {
        val rule = first.rule.rule
        if (!rule.carryOver || date == first.range.start) return first.carryIn
        val before = DateRange(first.range.start, date.minusDays(1))
        val ids = categoriesOf(plan, first.rule, minOf(first.range.end, maxOf(today, first.range.start)))
        return first.carryIn + perDays(rule, before.days) - spend.sum(plan.budget.currency, ids, before)
    }

    fun views(period: DateRange): List<BudgetView> = plans.mapNotNull { view(it, period) }

    /**
     * Средний бюджет на расчётный период: простая сумма работающих бюджетов, пересчитанных к нему.
     * Пересечения категорий намеренно не вычитаются.
     */
    fun average(period: DateRange): Map<String, Long> =
        plans.filter { it.runsAt(today) }
            .groupBy { it.budget.currency }
            .mapValues { (_, group) -> group.sumOf { perPeriod(it.ruleAt(today).rule, period) } }

    companion object {
        const val PERIODS_IN_YEAR = 12

        /** Лимит бюджета в пересчёте на расчётный период. */
        fun perPeriod(rule: BudgetRule, period: DateRange): Long = when (rule.cycle) {
            Cycle.MONTH -> rule.amount
            Cycle.YEAR -> divideRounded(rule.amount, PERIODS_IN_YEAR.toLong())
            else -> perDays(rule, period.days)
        }

        private fun perDays(rule: BudgetRule, days: Int): Long = when (rule.cycle) {
            Cycle.DAY -> rule.amount * days
            Cycle.WEEK -> divideRounded(rule.amount * days, 7)
            Cycle.CUSTOM -> divideRounded(rule.amount * days, rule.customDays.coerceAtLeast(1).toLong())
            Cycle.MONTH, Cycle.YEAR -> 0
        }

        private fun divideRounded(value: Long, by: Long): Long = Math.floorDiv(value + by / 2, by)
    }
}
