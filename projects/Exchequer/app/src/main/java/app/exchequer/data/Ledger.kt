package app.exchequer.data

import app.exchequer.domain.AccountState
import app.exchequer.domain.Balances
import app.exchequer.domain.Billing
import app.exchequer.domain.BudgetEngine
import app.exchequer.domain.DateRange
import app.exchequer.domain.REPAID_GROUP
import app.exchequer.domain.Recurrence
import app.exchequer.domain.SpendIndex
import app.exchequer.domain.Totals
import kotlinx.serialization.Serializable
import java.time.LocalDate

/** Содержимое базы, прочитанное за одну транзакцию. В этом же виде оно ложится в резервную копию. */
@Serializable
data class Tables(
    val accounts: List<Account> = emptyList(),
    val categories: List<Category> = emptyList(),
    val operations: List<Operation> = emptyList(),
    val budgets: List<Budget> = emptyList(),
    val rules: List<BudgetRule> = emptyList(),
    val links: List<BudgetCategory> = emptyList(),
    val scheduled: List<Scheduled> = emptyList(),
    val alerts: List<Alert> = emptyList(),
    val settings: List<Setting> = emptyList(),
)

/** Снимок данных на дату [today]: все экраны считают цифры только из него. */
class Ledger(private val tables: Tables, val today: LocalDate) {
    val accounts: List<Account> get() = tables.accounts
    val categories: List<Category> get() = tables.categories
    val operations: List<Operation> get() = tables.operations
    val scheduled: List<Scheduled> get() = tables.scheduled
    val alerts: List<Alert> get() = tables.alerts
    val prefs = Prefs(tables.settings.associate { it.key to it.value })

    val liveAccounts: List<Account> = accounts.filter { !it.archived }
    private val accountById = accounts.associateBy { it.id }
    private val categoryById = categories.associateBy { it.id }

    val billing = Billing(prefs.billingDay)
    val period: DateRange = billing.containing(today)

    val states: Map<Long, AccountState> by lazy { Balances.of(accounts, operations).all() }
    val totals: List<Totals> by lazy { app.exchequer.domain.totals(states.values) }

    /** Валюты счетов: сначала действующих, потом архивных, по которым осталась история. */
    val currencies: List<String> by lazy {
        (liveAccounts + accounts).map { it.currency }.distinct().ifEmpty { listOf(prefs.currency) }
    }

    /** Валюта, выбранная на главном экране, или первая доступная, если такой больше нет. */
    val currency: String get() = prefs.currency.takeIf { it in currencies } ?: currencies.first()

    val engine: BudgetEngine by lazy {
        BudgetEngine(
            tables.budgets, tables.rules, tables.links, categories, billing,
            SpendIndex(operations, accountById), today,
        )
    }

    fun account(id: Long?): Account? = accountById[id]
    fun category(id: Long?): Category? = categoryById[id]
    fun currencyOf(operation: Operation): String = accountById[operation.accountId]?.currency ?: "RUB"
    fun isOwn(accountId: Long): Boolean = accountById[accountId]?.type?.isLiability == false

    /** Погашение своими деньгами. Перевод с кредитки на кредит сюда не входит: это просто новый долг вместо старого. */
    fun isOwnRepayment(operation: Operation): Boolean = operation.type == OpType.REPAYMENT && isOwn(operation.accountId)

    /** Что входит в сумму расходов на «Финансах», в календаре и на виджете. В бюджеты погашение не входит. */
    fun isExpense(operation: Operation): Boolean = operation.isSpending || isOwnRepayment(operation)

    /** Куда отнести операцию на «Финансах»: категория, погашение долгов или null, если в сумму она не входит. */
    fun groupOf(operation: Operation, kind: CategoryKind): Long? = when {
        kind == CategoryKind.INCOME -> operation.categoryId.takeIf { operation.type == OpType.INCOME }
        operation.isSpending -> operation.categoryId
        isOwnRepayment(operation) -> REPAID_GROUP
        else -> null
    }

    fun categories(kind: CategoryKind): List<Category> = categories.filter { it.kind == kind && !it.archived }

    fun operationsIn(range: DateRange, currency: String): List<Operation> =
        operations.filter { it.date in range && currencyOf(it) == currency }

    /** Счета, с которых можно тратить и на которые можно получать доход. */
    val spendingAccounts: List<Account> get() = liveAccounts.filter { it.inExpenses && it.type != AccountType.LOAN }

    /** Название операции для списков: категория, направление перевода или вид записи. */
    fun titleOf(operation: Operation): String = when (operation.type) {
        OpType.EXPENSE, OpType.INCOME, OpType.INTEREST -> category(operation.categoryId)?.title ?: "Без категории"
        OpType.TRANSFER, OpType.REPAYMENT ->
            "${account(operation.accountId)?.name ?: "?"} → ${account(operation.toAccountId)?.name ?: "?"}"
        OpType.ADJUSTMENT -> "Корректировка"
    }

    fun titleOf(plan: Scheduled): String = plan.note.ifBlank {
        if (plan.type == OpType.TRANSFER) "${account(plan.accountId)?.name ?: "?"} → ${account(plan.toAccountId)?.name ?: "?"}"
        else category(plan.categoryId)?.name ?: "Без категории"
    }
}

/** Удалённая категория остаётся в истории с пометкой. */
val Category.title: String get() = if (archived) "$name (архивная категория)" else name

val Scheduled.recurrence: Recurrence get() = Recurrence(startDate, repeat, customDays, endDate)
