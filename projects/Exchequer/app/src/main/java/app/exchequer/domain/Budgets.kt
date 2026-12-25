package app.exchequer.domain

import app.exchequer.data.Account
import app.exchequer.data.Budget
import app.exchequer.data.BudgetCategory
import app.exchequer.data.BudgetRule
import app.exchequer.data.Category
import app.exchequer.data.CategoryKind
import app.exchequer.data.Cycle
import app.exchequer.data.Operation
import app.exchequer.data.Share
import java.time.LocalDate
import java.time.temporal.ChronoUnit
import java.util.PriorityQueue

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
    /** Остаток прошлого витка или его перерасход со знаком минус: что из них переходит, решают тумблеры бюджета. */
    val carryIn: Long,
    val spent: Long,
    /** Остатки, которые за этот виток передали другие бюджеты. */
    val received: Long = 0,
) {
    val limit: Long get() = rule.rule.ownLimit + carryIn + received
    val left: Long get() = limit - spent
}

/** Бюджет на экране: текущий виток крупно и всё за расчётный период мелко. */
data class BudgetView(
    val plan: BudgetPlan,
    val cycle: CycleState,
    val categories: Set<Long>,
    val periodSpent: Long,
    val periodLimit: Long,
    /** Получено от других бюджетов и передано другим за расчётный период. */
    val received: Long = 0,
    val passed: Long = 0,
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

/** Суммы по дням, которые записываются по порядку дат: быстрые итоги за отрезок. */
private class Purse {
    private val days = ArrayList<Long>()
    private val upTo = ArrayList<Long>()

    fun add(date: LocalDate, sum: Long) {
        days += date.toEpochDay()
        upTo += (upTo.lastOrNull() ?: 0) + sum
    }

    fun sum(from: LocalDate, to: LocalDate): Long = before(to.toEpochDay() + 1) - before(from.toEpochDay())

    private fun before(day: Long): Long {
        // За один день бывает несколько записей: нужно место перед первой из них.
        val i = days.binarySearch { if (it < day) -1 else 1 }.let { -it - 1 }
        return if (i == 0) 0 else upTo[i - 1]
    }
}

const val PERIODS_IN_YEAR = 12

/** Виток бюджета с началом [start], в который попадает [date]. */
fun cycleRange(rule: BudgetRule, start: LocalDate, date: LocalDate, billing: Billing): DateRange = when (rule.cycle) {
    Cycle.DAY -> DateRange(date, date)
    Cycle.WEEK -> weekOf(date)
    Cycle.MONTH -> billing.containing(date)
    Cycle.YEAR -> {
        val year = Math.floorDiv(billing.between(start, date), PERIODS_IN_YEAR) * PERIODS_IN_YEAR
        DateRange(billing.shifted(start, year).start, billing.shifted(start, year + PERIODS_IN_YEAR - 1).end)
    }
    Cycle.CUSTOM -> {
        val length = rule.customDays.coerceAtLeast(1).toLong()
        val first = start.plusDays(Math.floorDiv(ChronoUnit.DAYS.between(start, date), length) * length)
        DateRange(first, first.plusDays(length - 1))
    }
}

fun sameCycle(a: BudgetRule, b: BudgetRule) = a.cycle == b.cycle && (a.cycle != Cycle.CUSTOM || a.customDays == b.customDays)

/** С какого дня действует правка бюджета: [terms]: лимит и категории, [remainder]: тумблеры остатка и перерасхода. */
data class Effect(val terms: LocalDate, val remainder: LocalDate)

/**
 * Правка условий [now] на [rule], сделанная в день [day]. Лимит и категории меняются с начала текущего витка, а остаток
 * и перерасход считаются с начала расчётного периода: иначе дневной бюджет, которому сегодня включили перенос, забыл бы
 * все прошедшие дни месяца. Новый период бюджета тоже действует с начала расчётного.
 */
fun effectOf(now: BudgetRule?, rule: BudgetRule, start: LocalDate, day: LocalDate, billing: Billing): Effect {
    if (now == null || day <= start) return Effect(start, start)
    val cycle = maxOf(cycleRange(rule, start, day, billing).start, start)
    val period = minOf(cycle, maxOf(billing.containing(day).start, start))
    return Effect(if (sameCycle(now, rule) && now.onlyReceived == rule.onlyReceived) cycle else period, period)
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

    private val byId = plans.associateBy { it.budget.id }

    /**
     * Кому в день [date] достанется остаток бюджета [budget]. Удалённые, закончившиеся и выключенные получатели
     * выбывают, и их доли делят остальные. Кто ещё не начался, тот дождётся своих денег. [Share.SELF]: сам бюджет.
     */
    fun heirs(budget: Budget, rule: BudgetRule, date: LocalDate = today): List<Share> = rule.passTo.filter { share ->
        if (share.budgetId == Share.SELF) return@filter rule.carryOver && share.percent != 0
        val plan = byId[share.budgetId]
        val to = plan?.budget
        to != null && share.percent != 0 && to.currency == budget.currency && !(to.archived && date >= (to.archivedAt ?: date)) &&
            date <= (to.endDate ?: date) && plan.ruleAt(date).rule.active
    }

    /** Как разойдётся остаток [left], с которым бюджет закончил виток в день [closes]. */
    private fun deal(budget: Budget, rule: BudgetRule, left: Long, closes: LocalDate): Map<Long, Long> =
        heirs(budget, rule, closes.plusDays(1)).split(left, rule.passTo.given)

    /** Сколько из остатка [left] оставляет себе бюджет, закончивший виток в день [closes]. */
    private fun kept(budget: Budget, rule: BudgetRule, left: Long, closes: LocalDate): Long = when {
        !rule.carryOver -> 0
        rule.passTo.isEmpty() -> left
        else -> deal(budget, rule, left, closes)[Share.SELF] ?: 0
    }

    /** Отрезок и условия витка. [whole]: он дойдёт до своего конца, а не оборван сменой периода. */
    private class Turn(val range: DateRange, val rule: Rule, val whole: Boolean)

    /**
     * Виток, начинающийся с даты [from], и условия, по которым он считается. Новые условия с тем же
     * периодом действуют на весь текущий виток, а смена периода обрывает старый виток накануне.
     */
    private fun turnFrom(plan: BudgetPlan, from: LocalDate): Turn {
        var rule = plan.ruleAt(from)
        val natural = cycleRange(rule.rule, plan.budget.startDate, from, billing)
        for (later in plan.rules) {
            if (later.rule.validFrom <= from || later.rule.validFrom > natural.end) continue
            if (!sameCycle(rule.rule, later.rule)) return Turn(DateRange(from, later.rule.validFrom.minusDays(1)), rule, whole = false)
            rule = later
        }
        return Turn(DateRange(from, natural.end), rule, whole = true)
    }

    /** Что переходит из прошлого витка: остаток, перерасход или ничего. */
    private fun carry(budget: Budget, previous: CycleState?, rule: BudgetRule): Long {
        val before = previous?.rule?.rule ?: return 0
        if (!before.active || !rule.active || !sameCycle(before, rule)) return 0
        val left = previous.left
        return when {
            left > 0 -> if (rule.carryOver) kept(budget, before, left, previous.range.end) else 0
            else -> if (before.carryDebt && rule.carryDebt) left else 0
        }
    }

    private fun count(plan: BudgetPlan, turn: Turn, previous: CycleState?, purse: Purse?): CycleState {
        val range = turn.range
        val counted = plan.budget.endDate?.let { DateRange(range.start, minOf(range.end, it)) } ?: range
        val ids = categoriesOf(plan, turn.rule, minOf(range.end, maxOf(today, range.start)))
        // Переданное раньше, чем бюджет начался, ждёт его первого витка.
        val from = if (previous == null) LocalDate.MIN else range.start
        return CycleState(
            range, turn.rule, carry(plan.budget, previous, turn.rule.rule), spend.sum(plan.budget.currency, ids, counted),
            received = purse?.sum(from, range.end) ?: 0,
        )
    }

    private class Handovers {
        /** Кому передали: со следующего дня после конца витка. */
        val received = HashMap<Long, Purse>()

        /** Кто передал: последним днём витка. */
        val passed = HashMap<Long, Purse>()
    }

    private inner class Walk(val plan: BudgetPlan) {
        var turn = turnFrom(plan, plan.budget.startDate)
        var previous: CycleState? = null
        val closes: LocalDate get() = plan.budget.endDate?.let { minOf(it, turn.range.end) } ?: turn.range.end
    }

    /**
     * Передачи остатков за всю историю. Переданное видно получателю только со следующего дня, поэтому достаточно
     * закрывать витки всех бюджетов по порядку дат: тогда цепочки и даже круги считаются верно.
     */
    private val handovers: Handovers by lazy {
        val all = Handovers()
        val queue = PriorityQueue<Walk>(compareBy { it.closes })
        plans.filter { plan -> plan.rules.any { it.rule.passTo.isNotEmpty() } }.mapTo(queue, ::Walk)
        while (true) {
            val walk = queue.poll() ?: break
            val budget = walk.plan.budget
            val closes = walk.closes
            // Передают только законченные витки, а удалённый бюджет со дня удаления уже ничего не передаёт.
            if (closes >= (budget.archivedAt ?: today)) continue
            val state = count(walk.plan, walk.turn, walk.previous, all.received[budget.id])
            val rule = state.rule.rule
            if (rule.active && walk.turn.whole) {
                val parts = deal(budget, rule, state.left, closes) - Share.SELF
                for ((to, sum) in parts) all.received.getOrPut(to, ::Purse).add(closes.plusDays(1), sum)
                if (parts.isNotEmpty()) all.passed.getOrPut(budget.id, ::Purse).add(closes, parts.values.sum())
            }
            if (closes == budget.endDate) continue
            walk.previous = state
            walk.turn = turnFrom(walk.plan, closes.plusDays(1))
            queue += walk
        }
        all
    }

    /** Кому бюджет [id] может передавать остаток. Те, кто сам прямо или по цепочке передаёт ему, не подходят: вышел бы круг. */
    fun receivers(id: Long, currency: String): List<BudgetPlan> {
        fun leadsBack(from: Long): Boolean {
            val seen = linkedSetOf(from)
            val ahead = ArrayDeque(seen)
            while (ahead.isNotEmpty()) byId[ahead.removeFirst()]?.rules?.last()?.rule?.passTo.orEmpty().map { it.budgetId }.filterTo(ahead, seen::add)
            return id in seen
        }
        return plans.filter { !it.budget.archived && it.budget.currency == currency && (id == 0L || !leadsBack(it.budget.id)) }
    }

    /** Кто сейчас передаёт остаток бюджету [id]. */
    fun givers(id: Long): List<BudgetPlan> = plans.filter { plan -> plan.budget.id != id && plan.runsAt(today) && plan.ruleAt(today).rule.passTo.any { it.budgetId == id && it.percent != 0 } }

    /** Все витки бюджета от начала до того, в который попадает [until]. */
    fun cycles(plan: BudgetPlan, until: LocalDate): List<CycleState> = buildList {
        val last = plan.budget.endDate?.let { minOf(it, until) } ?: until
        val purse = handovers.received[plan.budget.id]
        var date = plan.budget.startDate
        while (date <= last) {
            val turn = turnFrom(plan, date)
            add(count(plan, turn, lastOrNull(), purse))
            date = turn.range.end.plusDays(1)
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
        val purse = handovers.received[budget.id]
        fun received(from: LocalDate) = purse?.sum(if (from <= budget.startDate) LocalDate.MIN else from, alive.end) ?: 0
        val limit = when (rule.cycle) {
            Cycle.MONTH -> cycle.limit
            Cycle.YEAR -> {
                val before = if (cycle.range.start < alive.start) {
                    spend.sum(budget.currency, ids, DateRange(maxOf(cycle.range.start, budget.startDate), alive.start.minusDays(1)))
                } else {
                    0
                }
                val periodsLeft = billing.between(alive.start, cycle.range.end) + 1
                divideRounded(rule.ownLimit + cycle.carryIn + received(cycle.range.start) - before, periodsLeft.toLong())
            }
            else -> alive.dates().map { plan.ruleAt(it).rule }
                .groupingBy { it }.eachCount().entries
                .sumOf { (r, days) -> perDays(r, days) } + carryAtStart + received(alive.start)
        }
        return BudgetView(
            plan, cycle, ids, spent, limit, received(alive.start),
            passed = handovers.passed[budget.id]?.sum(alive.start, alive.end) ?: 0,
        )
    }

    /**
     * Сколько перешло на начало расчётного периода. Неделя может начаться раньше него, тогда по тем же правилам
     * переходит и то, что накопилось за её дни до этой даты. Полученное за эти дни остаётся доступным всю неделю.
     */
    private fun carryInto(plan: BudgetPlan, first: CycleState, date: LocalDate): Long {
        val rule = first.rule.rule
        if (date == first.range.start) return first.carryIn
        val before = DateRange(first.range.start, date.minusDays(1))
        val ids = categoriesOf(plan, first.rule, minOf(first.range.end, maxOf(today, first.range.start)))
        val received = handovers.received[plan.budget.id]?.sum(before.start, before.end) ?: 0
        val rest = perDays(rule, before.days) + received - spend.sum(plan.budget.currency, ids, before)
        return first.carryIn + when {
            rest > 0 -> maxOf(kept(plan.budget, rule, rest, before.end), minOf(rest, received))
            else -> if (rule.carryDebt) rest else 0
        }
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
        /** Лимит бюджета в пересчёте на расчётный период. */
        fun perPeriod(rule: BudgetRule, period: DateRange): Long = when (rule.cycle) {
            Cycle.MONTH -> rule.ownLimit
            Cycle.YEAR -> divideRounded(rule.ownLimit, PERIODS_IN_YEAR.toLong())
            else -> perDays(rule, period.days)
        }

        private fun perDays(rule: BudgetRule, days: Int): Long = when (rule.cycle) {
            Cycle.DAY -> rule.ownLimit * days
            Cycle.WEEK -> divideRounded(rule.ownLimit * days, 7)
            Cycle.CUSTOM -> divideRounded(rule.ownLimit * days, rule.customDays.coerceAtLeast(1).toLong())
            Cycle.MONTH, Cycle.YEAR -> 0
        }

        private fun divideRounded(value: Long, by: Long): Long = Math.floorDiv(value + by / 2, by)
    }
}
