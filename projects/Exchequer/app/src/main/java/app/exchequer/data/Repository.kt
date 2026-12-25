package app.exchequer.data

import androidx.room.withTransaction
import app.exchequer.domain.AccountState
import app.exchequer.domain.Balances
import app.exchequer.domain.Billing
import app.exchequer.domain.cycleRange
import app.exchequer.domain.effectOf
import app.exchequer.domain.interestShare
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.runningFold
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import java.time.LocalDate

/** Операция из редактора. Погашение отдельно не выбирается: оно следует из счёта получателя. */
data class OperationDraft(
    val id: Long = 0,
    val type: OpType,
    val date: LocalDate,
    val amount: Long,
    val accountId: Long,
    val toAccountId: Long? = null,
    val toAmount: Long? = null,
    val interestPart: Long = 0,
    val commission: Long = 0,
    val categoryId: Long? = null,
    val note: String = "",
)

/** Что стало с деньгами нового кредита. */
sealed interface LoanOrigin {
    /** Кредит взят до начала учёта: записывается только остаток долга. */
    data object Earlier : LoanOrigin
    data class ToAccount(val accountId: Long) : LoanOrigin
    data class Spent(val categoryId: Long) : LoanOrigin
}

/** Исполненная запланированная операция: нужна для уведомления. */
data class Executed(val plan: Scheduled, val operation: Operation)

class Repository(private val db: AppDatabase, scope: CoroutineScope, today: LocalDate = LocalDate.now()) {
    private val dao = db.dao()
    private val dueLock = Mutex()
    private val todayFlow = MutableStateFlow(today)

    private val tables = db.invalidationTracker.createFlow(*AppDatabase.TABLES)
        .runningFold<Set<String>, Tables?>(null) { old, changed -> read(old, changed) }
        .drop(1)
        .filterNotNull()

    /** null, пока база ещё не прочитана. */
    val ledger: StateFlow<Ledger?> =
        combine(tables, todayFlow) { data, day -> Ledger(data, day) }.stateIn(scope, SharingStarted.Eagerly, null)

    val today: LocalDate get() = todayFlow.value

    suspend fun current(): Ledger = ledger.filterNotNull().first()

    /** Вызывается при входе в приложение и после полуночи. */
    fun setToday(date: LocalDate) {
        todayFlow.value = date
    }

    /** Перечитывает только изменившиеся таблицы, но в одной транзакции: экран не увидит половину правки. */
    private suspend fun read(old: Tables?, changed: Set<String>): Tables = db.withTransaction {
        val base = old ?: Tables()
        fun stale(table: String) = old == null || table in changed
        Tables(
            accounts = if (stale("accounts")) dao.accounts() else base.accounts,
            categories = if (stale("categories")) dao.categories() else base.categories,
            operations = if (stale("operations")) dao.operations() else base.operations,
            budgets = if (stale("budgets")) dao.budgets() else base.budgets,
            rules = if (stale("budget_rules")) dao.rules() else base.rules,
            links = if (stale("budget_categories")) dao.links() else base.links,
            scheduled = if (stale("scheduled")) dao.scheduled() else base.scheduled,
            alerts = if (stale("alerts")) dao.alerts() else base.alerts,
            settings = if (stale("settings")) dao.settings() else base.settings,
        )
    }

    suspend fun prepare() = db.withTransaction {
        if (dao.categories().isEmpty()) {
            CategoryKind.entries.forEach { kind ->
                Standard.categories.filter { it.kind == kind }.forEachIndexed { i, standard -> dao.add(standard.create(i)) }
            }
        }
        recountCarry()
    }

    suspend fun set(key: String, value: Any) = dao.set(Setting(key, value.toString()))

    // ---------- Операции ----------

    suspend fun save(draft: OperationDraft): Long = db.withTransaction {
        val old = if (draft.id == 0L) null else dao.operation(draft.id)
        val operation = Operation(
            id = draft.id,
            type = if (draft.type == OpType.TRANSFER && isLiability(draft.toAccountId)) OpType.REPAYMENT else draft.type,
            date = draft.date,
            amount = draft.amount,
            accountId = draft.accountId,
            toAccountId = draft.toAccountId,
            toAmount = draft.toAmount,
            interestPart = draft.interestPart,
            categoryId = draft.categoryId,
            note = draft.note.trim(),
            scheduledId = old?.scheduledId,
            parentId = old?.parentId,
        )
        val id = if (old == null) dao.add(operation.copy(id = 0)) else draft.id.also { dao.update(operation) }
        if (operation.isTransferLike) saveCommission(operation.copy(id = id), draft.commission)
        id
    }

    private suspend fun isLiability(accountId: Long?) = accountId?.let { dao.account(it) }?.type?.isLiability == true

    private suspend fun saveCommission(transfer: Operation, sum: Long): Operation? {
        val old = dao.childrenOf(transfer.id).firstOrNull()
        if (sum <= 0) {
            old?.let { dao.deleteOperation(it.id) }
            return null
        }
        val commission = Operation(
            id = old?.id ?: 0, type = OpType.EXPENSE, date = transfer.date, amount = sum, accountId = transfer.accountId,
            categoryId = feesCategory(), note = old?.note ?: "Комиссия за перевод", scheduledId = transfer.scheduledId, parentId = transfer.id,
        )
        return if (old == null) commission.copy(id = dao.add(commission)) else commission.also { dao.update(it) }
    }

    private suspend fun feesCategory(): Long {
        val category = dao.standardCategory(Standard.FEES)
            ?: return dao.add(Standard.categories.first { it.key == Standard.FEES }.create(dao.categories().size))
        if (category.archived) dao.update(category.copy(archived = false))
        return category.id
    }

    /** Вместе с переводом удаляется и его комиссия. */
    suspend fun deleteOperation(id: Long) = dao.deleteOperation(id)

    /** Проценты, которые начислил банк: увеличивают обязательство и сразу считаются расходом. */
    suspend fun accrueInterest(accountId: Long, sum: Long, date: LocalDate, note: String = "") = db.withTransaction {
        dao.add(
            Operation(
                type = OpType.INTEREST, date = date, amount = sum, accountId = accountId,
                categoryId = feesCategory(), note = note.trim(),
            ),
        )
    }

    /** Сверка: [principal] меняет баланс (у долга: долг), [interest]: накопленные проценты. */
    suspend fun adjust(accountId: Long, principal: Long, interest: Long = 0, date: LocalDate = today, note: String = "") {
        if (principal == 0L && interest == 0L) return
        dao.add(
            Operation(
                type = OpType.ADJUSTMENT, date = date, amount = principal, accountId = accountId,
                interestPart = interest, note = note.trim(),
            ),
        )
    }

    // ---------- Счета ----------

    suspend fun createAccount(account: Account, origin: LoanOrigin = LoanOrigin.Earlier, date: LocalDate = today): Long =
        db.withTransaction {
            val order = (dao.accounts().maxOfOrNull { it.sortOrder } ?: -1) + 1
            val taken = account.initialBalance
            val fresh = account.type == AccountType.LOAN && origin != LoanOrigin.Earlier
            // Долг нового кредита появится из операции ниже, иначе он посчитался бы дважды.
            val id = dao.add(account.copy(id = 0, sortOrder = order, initialBalance = if (fresh) 0 else taken))
            if (fresh && taken > 0) {
                dao.add(
                    when (origin) {
                        is LoanOrigin.ToAccount -> Operation(
                            type = OpType.TRANSFER, date = date, amount = taken, accountId = id,
                            toAccountId = origin.accountId, note = "Выдача кредита",
                        )
                        is LoanOrigin.Spent -> Operation(
                            type = OpType.EXPENSE, date = date, amount = taken, accountId = id,
                            categoryId = origin.categoryId, note = "Покупка в кредит",
                        )
                        LoanOrigin.Earlier -> error("Старый кредит не создаёт операций")
                    },
                )
            }
            id
        }

    suspend fun updateAccount(account: Account) = dao.update(account)

    /** Счёт уходит в архив вместе со своими запланированными операциями. Остаток можно перевести на [moveTo]. */
    suspend fun archiveAccount(id: Long, moveTo: Long? = null) = db.withTransaction {
        val account = dao.account(id) ?: return@withTransaction
        if (moveTo != null) {
            val rest = Balances.of(dao.accounts(), dao.operations()).state(id)?.balance ?: 0
            if (rest > 0) save(OperationDraft(type = OpType.TRANSFER, date = today, amount = rest, accountId = id, toAccountId = moveTo, note = "Остаток при удалении счёта"))
        }
        dao.update(account.copy(archived = true))
        dao.stopScheduledOf(id)
    }

    suspend fun restoreAccount(id: Long) = db.withTransaction {
        dao.account(id)?.let { dao.update(it.copy(archived = false)) }
    }

    // ---------- Категории ----------

    suspend fun saveCategory(category: Category): Long = db.withTransaction {
        if (category.id != 0L) {
            dao.update(category)
            category.id
        } else {
            val order = (dao.categories().filter { it.kind == category.kind }.maxOfOrNull { it.sortOrder } ?: -1) + 1
            dao.add(category.copy(sortOrder = order))
        }
    }

    suspend fun setCategoryArchived(category: Category, archived: Boolean) = dao.update(category.copy(archived = archived))

    suspend fun reorderCategories(ids: List<Long>) = db.withTransaction {
        val byId = dao.categories().associateBy { it.id }
        dao.updateCategories(ids.mapIndexedNotNull { i, id -> byId[id]?.copy(sortOrder = i) })
    }

    suspend fun resetCategory(category: Category) {
        val standard = Standard.of(category) ?: return
        dao.update(category.copy(name = standard.name, icon = standard.icon, color = standard.color, archived = false))
    }

    /** Возвращает стандартным категориям вид, порядок и место в списке. Свои остаются как есть, после них. */
    suspend fun resetStandardCategories() = db.withTransaction {
        val all = dao.categories()
        CategoryKind.entries.forEach { kind ->
            val order = Standard.categories.filter { it.kind == kind }.map { it.key }
            val (standard, own) = all.filter { it.kind == kind }.partition { it.standardKey in order }
            val restored = standard.sortedBy { order.indexOf(it.standardKey) }.map {
                val origin = Standard.of(it)!!
                it.copy(name = origin.name, icon = origin.icon, color = origin.color, archived = false)
            }
            dao.updateCategories((restored + own).mapIndexed { i, category -> category.copy(sortOrder = i) })
        }
    }

    // ---------- Бюджеты ----------

    /**
     * С какого дня действует правка, решает [effectOf]. Прошлые витки остаются при своих условиях, а новая дата начала
     * пересчитывает бюджет с неё целиком. Правка только названия или примечания условий не меняет.
     */
    suspend fun saveBudget(budget: Budget, rule: BudgetRule, included: Set<Long>, excluded: Set<Long>, billing: Billing): Long =
        db.withTransaction {
            val old = if (budget.id == 0L) null else dao.budget(budget.id)
            val id = if (old == null) {
                dao.add(budget.copy(sortOrder = (dao.budgets().maxOfOrNull { it.sortOrder } ?: -1) + 1))
            } else {
                budget.id.also { dao.update(budget) }
            }
            if (old != null && old.startDate != budget.startDate) forgetRules(id, from = LocalDate.MIN)
            val links = included.map { BudgetCategory(0, it) } + excluded.map { BudgetCategory(0, it, excluded = true) }
            val now = dao.rulesOf(id).lastOrNull()
            val same = now != null && now.sameTerms(rule) && dao.linksOf(now.id).map { it.copy(ruleId = 0) }.toSet() == links.toSet()
            if (!same) putRule(id, budget.startDate, rule, links, billing, today)
            id
        }

    /** Записывает условия так, как если бы их задали в день [day]. */
    private suspend fun putRule(id: Long, start: LocalDate, rule: BudgetRule, links: List<BudgetCategory>, billing: Billing, day: LocalDate) {
        val now = dao.rulesOf(id).lastOrNull()
        val effect = effectOf(now, rule, start, day, billing)
        forgetRules(id, effect.terms)
        if (effect.remainder < effect.terms && now != null && now.remainder != rule.remainder) spreadRemainder(id, rule, since = effect.remainder)
        val ruleId = dao.add(rule.copy(id = 0, budgetId = id, validFrom = effect.terms))
        dao.addLinks(links.map { it.copy(ruleId = ruleId) })
    }

    private suspend fun forgetRules(id: Long, from: LocalDate) {
        dao.deleteLinksFrom(id, from)
        dao.deleteRulesFrom(id, from)
    }

    /** Тумблеры, от которых зависит судьба остатка и перерасхода. */
    private val BudgetRule.remainder get() = Triple(carryOver, carryDebt, passTo)

    private fun BudgetRule.withRemainder(of: BudgetRule) = copy(carryOver = of.carryOver, carryDebt = of.carryDebt, passTo = of.passTo)

    /** Переписывает эти тумблеры у прежних условий начиная с [since]. Лимиты и категории прошедших дней не меняются. */
    private suspend fun spreadRemainder(id: Long, rule: BudgetRule, since: LocalDate) {
        val (before, after) = dao.rulesOf(id).partition { it.validFrom < since }
        after.forEach { dao.update(it.withRemainder(rule)) }
        val base = before.lastOrNull() ?: return
        if (after.any { it.validFrom == since }) return
        val copy = dao.add(base.copy(id = 0, validFrom = since).withRemainder(rule))
        dao.addLinks(dao.linksOf(base.id).map { it.copy(ruleId = copy) })
    }

    /**
     * До версии 1.2 перенос, включённый у готового бюджета, считался только с дня правки. После обновления и после
     * восстановления старой копии правки текущего расчётного периода один раз проигрываются заново по новым правилам.
     */
    private suspend fun recountCarry() {
        if (dao.unset(Keys.RECOUNT_CARRY) == 0) return
        val billing = Billing(Prefs(dao.settings().associate { it.key to it.value }).billingDay)
        for (budget in dao.budgets()) {
            val since = maxOf(billing.containing(today).start, budget.startDate)
            val edits = dao.rulesOf(budget.id).filter { it.validFrom > since }.map { it to dao.linksOf(it.id) }
            if (edits.isEmpty() || !edits.last().first.carryOver) continue
            forgetRules(budget.id, since.plusDays(1))
            for ((rule, links) in edits) putRule(budget.id, budget.startDate, rule, links, billing, day = rule.validFrom)
        }
    }

    private fun BudgetRule.sameTerms(other: BudgetRule) =
        this == other.copy(id = id, budgetId = budgetId, validFrom = validFrom)

    suspend fun setBudgetArchived(budget: Budget, archived: Boolean, billing: Billing) = db.withTransaction {
        dao.update(budget.copy(archived = archived, archivedAt = if (archived) today else null))
        val since = budget.archivedAt
        if (!archived && since != null) skipArchive(budget, since, billing)
    }

    /** Время в архиве считается выключенным: иначе за него накопились бы переносы и остатки для других бюджетов. */
    private suspend fun skipArchive(budget: Budget, since: LocalDate, billing: Billing) {
        val last = dao.rulesOf(budget.id).last()
        fun cycleOf(day: LocalDate) = maxOf(cycleRange(last, budget.startDate, maxOf(day, budget.startDate), billing).start, budget.startDate)
        val from = cycleOf(since)
        val back = cycleOf(today)
        if (!last.active || from >= back) return
        val links = dao.linksOf(last.id)
        for ((day, active) in listOf(from to false, back to true)) {
            val id = dao.add(last.copy(id = 0, validFrom = day, active = active))
            dao.addLinks(links.map { it.copy(ruleId = id) })
        }
    }

    /** Ставит бюджеты [ids] в этом порядке на места, которые они занимали вместе. Остальные не двигаются. */
    suspend fun reorderBudgets(ids: List<Long>) = db.withTransaction {
        val all = dao.budgets()
        val byId = all.associateBy { it.id }
        val moved = ids.mapNotNull(byId::get).iterator()
        dao.updateBudgets(all.map { if (it.id in ids) moved.next() else it }.mapIndexed { i, budget -> budget.copy(sortOrder = i) })
    }

    // ---------- Запланированные операции ----------

    /** Создаёт план. За [pastDates] (выбранные пользователем прошедшие даты) операции появляются сразу. */
    suspend fun addScheduled(plan: Scheduled, pastDates: List<LocalDate> = emptyList()): List<Executed> = db.withTransaction {
        val next = plan.recurrence.onOrAfter(maxOf(plan.startDate, today.plusDays(1)))
        // Разовая операция с прошедшей датой плана не требует: это просто операция.
        val id = if (next == null && plan.repeat == Repeat.NEVER) 0 else dao.add(plan.copy(id = 0, nextDate = next, active = plan.active && next != null))
        val balances = Balances.of(dao.accounts(), dao.operations())
        pastDates.sorted().map { execute(plan.copy(id = id), it, balances) }
    }

    suspend fun updateScheduled(plan: Scheduled) = dao.update(plan)

    /** После паузы пропущенные даты не навёрстываются: план продолжается с ближайшей. */
    suspend fun setScheduledActive(plan: Scheduled, active: Boolean) {
        val next = if (active) plan.recurrence.onOrAfter(maxOf(plan.nextDate ?: today, today)) else plan.nextDate
        dao.update(plan.copy(active = active && next != null, nextDate = next))
    }

    suspend fun deleteScheduled(id: Long) = dao.deleteScheduled(id)

    /** Исполняет всё, что наступило к [date], включая дни, когда приложение не открывали. */
    suspend fun runDue(date: LocalDate): List<Executed> = dueLock.withLock {
        db.withTransaction {
            val due = dao.scheduled().filter { it.active && it.nextDate != null && it.nextDate <= date }
            if (due.isEmpty()) return@withTransaction emptyList()
            val balances = Balances.of(dao.accounts(), dao.operations())
            val done = due.flatMap { plan -> plan.recurrence.between(plan.nextDate!!, date).map { it to plan } }
                .sortedBy { it.first }
                .map { (day, plan) -> execute(plan, day, balances, warn = true) }
            for (plan in due) {
                if (plan.repeat == Repeat.NEVER) {
                    dao.deleteScheduled(plan.id)
                } else {
                    val next = plan.recurrence.after(date)
                    dao.update(plan.copy(nextDate = next, active = next != null))
                }
            }
            done
        }
    }

    private suspend fun execute(plan: Scheduled, date: LocalDate, balances: Balances, warn: Boolean = false): Executed {
        val target = balances.state(plan.toAccountId ?: 0)
        val repayment = plan.type == OpType.TRANSFER && target?.account?.type?.isLiability == true
        val paid = plan.toAmount ?: plan.amount
        val draft = Operation(
            type = if (repayment) OpType.REPAYMENT else plan.type,
            date = date, amount = plan.amount, accountId = plan.accountId, toAccountId = plan.toAccountId, toAmount = plan.toAmount,
            interestPart = if (repayment) interestShare(paid, target!!, target.account.interestFirst ?: true) else 0,
            categoryId = plan.categoryId, note = plan.note, scheduledId = plan.id.takeIf { it != 0L },
        )
        val operation = draft.copy(id = dao.add(draft))
        balances.apply(operation)
        if (operation.isTransferLike) saveCommission(operation, plan.commission)?.let(balances::apply)
        if (warn && operation.type != OpType.INCOME && balances.state(plan.accountId)?.isShort == true) {
            dao.add(Alert(date = date, title = titleOf(plan)))
        }
        return Executed(plan, operation)
    }

    private val AccountState.isShort: Boolean
        get() = if (account.type.isLiability) account.creditLimit > 0 && available < 0 else balance < 0

    private suspend fun titleOf(plan: Scheduled): String = plan.note.ifBlank {
        val names = dao.accounts().associate { it.id to it.name }
        if (plan.type == OpType.TRANSFER) "${names[plan.accountId]} → ${names[plan.toAccountId]}"
        else dao.categories().firstOrNull { it.id == plan.categoryId }?.name.orEmpty()
    }

    suspend fun clearAlerts() = dao.clearAlerts()

    // ---------- Резервная копия ----------

    suspend fun snapshot(): Tables = read(null, emptySet())

    /** Полностью заменяет данные содержимым копии. Настройки этого телефона сохраняются. */
    suspend fun replaceAll(tables: Tables) = db.withTransaction {
        dao.wipeAccounts(); dao.wipeCategories(); dao.wipeOperations(); dao.wipeBudgets(); dao.wipeRules()
        dao.wipeLinks(); dao.wipeScheduled(); dao.clearAlerts(); dao.wipeSettings(Keys.deviceOnly)
        dao.addAccounts(tables.accounts)
        dao.addCategories(tables.categories)
        dao.addOperations(tables.operations)
        dao.addBudgets(tables.budgets)
        dao.addRules(tables.rules)
        dao.addLinks(tables.links)
        dao.addScheduled(tables.scheduled)
        dao.addAlerts(tables.alerts)
        dao.addSettings(tables.settings.filter { it.key !in Keys.deviceOnly })
        recountCarry()
    }
}
