package app.exchequer.domain

import app.exchequer.data.Account
import app.exchequer.data.AccountType
import app.exchequer.data.Budget
import app.exchequer.data.BudgetCategory
import app.exchequer.data.BudgetRule
import app.exchequer.data.Category
import app.exchequer.data.CategoryKind
import app.exchequer.data.Cycle
import app.exchequer.data.OpType
import app.exchequer.data.Operation
import app.exchequer.data.Share
import java.time.LocalDate

/** Дата в виде "24.12.2026". */
fun d(text: String): LocalDate = text.split('.').let { (day, month, year) -> LocalDate.of(year.toInt(), month.toInt(), day.toInt()) }

/** Рубли в копейки. */
val Int.rub: Long get() = this * 100L

const val CASH = 1L
const val CARD = 2L
const val SAVINGS = 3L
const val CREDIT = 4L
const val LOAN = 5L
const val DOLLARS = 6L

const val FOOD = 11L
const val CAFE = 12L
const val BUS = 13L
const val CLOTHES = 14L
const val SALARY = 21L

fun account(id: Long, type: AccountType, start: Long = 0, edit: Account.() -> Account = { this }) =
    Account(id = id, type = type, name = "Счёт $id", icon = "wallet", color = 0, initialBalance = start).edit()

fun category(id: Long, kind: CategoryKind = CategoryKind.EXPENSE) =
    Category(id = id, kind = kind, name = "Категория $id", color = 0, icon = "cart")

val CATEGORIES = listOf(category(FOOD), category(CAFE), category(BUS), category(CLOTHES), category(SALARY, CategoryKind.INCOME))

private var nextId = 1L

fun expense(date: String, sum: Int, categoryId: Long = FOOD, account: Long = CARD) =
    Operation(id = nextId++, type = OpType.EXPENSE, date = d(date), amount = sum.rub, accountId = account, categoryId = categoryId)

fun income(date: String, sum: Int, account: Long = CARD) =
    Operation(id = nextId++, type = OpType.INCOME, date = d(date), amount = sum.rub, accountId = account, categoryId = SALARY)

fun move(date: String, sum: Int, from: Long, to: Long, type: OpType = OpType.TRANSFER, interest: Long = 0, credited: Long? = null) =
    Operation(
        id = nextId++, type = type, date = d(date), amount = sum.rub, accountId = from, toAccountId = to,
        toAmount = credited, interestPart = interest,
    )

/** Собирает движок бюджетов из коротких описаний. */
class BudgetsSetup(private val today: String, private val startDay: Int = 1) {
    private val budgets = mutableListOf<Budget>()
    private val rules = mutableListOf<BudgetRule>()
    private val links = mutableListOf<BudgetCategory>()

    fun budget(
        id: Long, sum: Int, cycle: Cycle, vararg categories: Long, from: String, until: String? = null,
        carry: Boolean = false, debt: Boolean = carry, rest: Boolean = false, except: Set<Long> = emptySet(), days: Int = 30, currency: String = "RUB",
        passTo: Long? = null, shares: List<Share> = listOfNotNull(passTo?.let { Share(it) }), onlyReceived: Boolean = false, archived: String? = null,
    ) = apply {
        budgets += Budget(
            id = id, name = "Бюджет $id", currency = currency, startDate = d(from), endDate = until?.let(::d),
            archived = archived != null, archivedAt = archived?.let(::d),
        )
        rule(id, from, sum, cycle, *categories, carry = carry, debt = debt, rest = rest, except = except, days = days, shares = shares, onlyReceived = onlyReceived)
    }

    fun rule(
        budget: Long, validFrom: String, sum: Int, cycle: Cycle, vararg categories: Long,
        carry: Boolean = false, debt: Boolean = carry, rest: Boolean = false, except: Set<Long> = emptySet(), days: Int = 30, active: Boolean = true,
        passTo: Long? = null, shares: List<Share> = listOfNotNull(passTo?.let { Share(it) }), onlyReceived: Boolean = false,
    ) = apply {
        val rule = BudgetRule(
            id = rules.size + 1L, budgetId = budget, validFrom = d(validFrom), amount = sum.rub, cycle = cycle,
            customDays = days, carryOver = carry, carryDebt = debt, passTo = shares, onlyReceived = onlyReceived, allUnselected = rest, active = active,
        )
        rules += rule
        links += categories.map { BudgetCategory(rule.id, it) }
        links += except.map { BudgetCategory(rule.id, it, excluded = true) }
    }

    fun engine(vararg operations: Operation): BudgetEngine {
        val accounts = listOf(account(CARD, AccountType.DEBIT), account(DOLLARS, AccountType.DEBIT) { copy(currency = "USD") })
        val spend = SpendIndex(operations.toList(), accounts.associateBy { it.id })
        return BudgetEngine(budgets, rules, links, CATEGORIES, Billing(startDay), spend, d(today))
    }
}

fun BudgetEngine.plan(id: Long) = plans.first { it.budget.id == id }

/** Бюджет в расчётном периоде, куда попадает дата. */
fun BudgetEngine.at(id: Long, date: String, startDay: Int = 1) = view(plan(id), Billing(startDay).containing(d(date)))
