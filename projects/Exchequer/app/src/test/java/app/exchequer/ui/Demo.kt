package app.exchequer.ui

import app.exchequer.data.AccountType
import app.exchequer.data.Budget
import app.exchequer.data.BudgetRule
import app.exchequer.data.Category
import app.exchequer.data.CategoryKind
import app.exchequer.data.Cycle
import app.exchequer.data.Keys
import app.exchequer.data.LoanOrigin
import app.exchequer.data.OpType
import app.exchequer.data.OperationDraft
import app.exchequer.data.Repeat
import app.exchequer.data.Repository
import app.exchequer.data.Scheduled
import app.exchequer.domain.Billing
import app.exchequer.domain.d
import app.exchequer.domain.rub
import app.exchequer.ui.accounts.template
import java.time.LocalDate
import kotlin.random.Random

val TODAY: LocalDate = d("24.12.2026")

/** Выдуманные данные для проверки экранов: счета всех типов, три месяца операций, бюджеты и планы. */
suspend fun Repository.fillDemo() {
    prepare()
    val categories = snapshot().categories
    fun id(key: String) = categories.first { it.standardKey == key }.id
    val cash = createAccount(AccountType.CASH.template().copy(initialBalance = 30_000.rub))
    val card = createAccount(AccountType.DEBIT.template().copy(name = "Карта", initialBalance = 50_000.rub))
    val credit = createAccount(AccountType.CREDIT_CARD.template().copy(name = "Кредитка", initialBalance = 40_000.rub, creditLimit = 300_000.rub, interestFirst = true))
    createAccount(AccountType.LOAN.template().copy(name = "Кредит на ремонт", loanAmount = 400_000.rub, loanRate = "14,9 % годовых", initialBalance = 262_000.rub), LoanOrigin.Earlier)
    createAccount(AccountType.CUSTOM.template().copy(name = "Вклад", icon = "bank", initialBalance = 500_000.rub, inTotalBalance = false, inExpenses = false))
    val dollars = createAccount(AccountType.DEBIT.template().copy(name = "Долларовая карта", icon = "globe", color = 0xFF4E9A6B.toInt(), currency = "USD", initialBalance = 340.rub))
    saveCategory(Category(kind = CategoryKind.EXPENSE, name = "Книги", color = 0xFF6B79C4.toInt(), icon = "books"))
    saveCategory(categories.first { it.standardKey == "cafe" }.copy(name = "Кафе и рестораны"))

    val random = Random(7)
    suspend fun spend(date: LocalDate, key: String, sum: Int, from: Long = card, note: String = "") =
        save(OperationDraft(type = OpType.EXPENSE, date = date, amount = sum.rub + random.nextInt(100), accountId = from, categoryId = id(key), note = note))
    var day = d("1.10.2026")
    while (day <= TODAY) {
        if (day.dayOfMonth == 5) save(OperationDraft(type = OpType.INCOME, date = day, amount = 95_000.rub, accountId = card, categoryId = id("salary")))
        if (day.dayOfMonth == 20) save(OperationDraft(type = OpType.INCOME, date = day, amount = 18_500.rub, accountId = cash, categoryId = id("side_job"), note = "Настройка сайта"))
        if (day.dayOfMonth == 1) spend(day, "housing", 32_000, note = "Аренда квартиры")
        if (day.dayOfMonth == 10) spend(day, "utilities", 5_400)
        if (random.nextInt(10) < 7) spend(day, "food", random.nextInt(250, 2_600), if (random.nextBoolean()) card else cash, if (random.nextInt(4) == 0) "Рынок" else "")
        if (random.nextInt(10) < 4) spend(day, "transport", random.nextInt(50, 420))
        if (random.nextInt(10) < 3) spend(day, "cafe", random.nextInt(300, 2_400), credit)
        if (random.nextInt(10) < 1) spend(day, "clothes", random.nextInt(1_500, 7_000), credit)
        if (random.nextInt(20) < 1) spend(day, "fun", random.nextInt(500, 3_000))
        if (random.nextInt(20) < 1) spend(day, "health", random.nextInt(400, 4_000), cash)
        if (day.dayOfMonth == 12) spend(day, "phone", 750)
        if (day.dayOfMonth == 14) spend(day, "sport", 2_900)
        if (day.dayOfMonth == 17) spend(day, "gifts", 3_200, note = "День рождения Лены")
        if (day.dayOfMonth == 18) {
            accrueInterest(credit, 1_240.rub, day)
            save(OperationDraft(type = OpType.TRANSFER, date = day, amount = 15_000.rub, accountId = card, toAccountId = credit, interestPart = 1_240.rub))
        }
        day = day.plusDays(1)
    }
    save(OperationDraft(type = OpType.EXPENSE, date = TODAY, amount = 1_250.rub, accountId = card, categoryId = id("food"), note = "Продукты к ужину"))
    save(OperationDraft(type = OpType.EXPENSE, date = TODAY, amount = 60.rub, accountId = card, categoryId = id("transport")))
    save(OperationDraft(type = OpType.TRANSFER, date = TODAY, amount = 5_000.rub, accountId = card, toAccountId = cash, commission = 50.rub))
    save(OperationDraft(type = OpType.EXPENSE, date = d("22.12.2026"), amount = 24.rub, accountId = dollars, categoryId = id("fun"), note = "Подписка"))
    adjust(cash, principal = -300.rub, date = d("23.12.2026"), note = "Пересчитал кошелёк")

    val billing = Billing(1)
    suspend fun budget(name: String, sum: Int, cycle: Cycle, vararg keys: String, from: String = "1.10.2026", carry: Boolean = false, rest: Boolean = false) = saveBudget(
        Budget(name = name, startDate = d(from)), BudgetRule(budgetId = 0, validFrom = TODAY, amount = sum.rub, cycle = cycle, carryOver = carry, allUnselected = rest),
        keys.map(::id).toSet(), emptySet(), billing,
    )
    budget("Питание", 30_000, Cycle.MONTH, "food", "cafe")
    budget("Повседневное", 45_000, Cycle.MONTH, "food", "transport", "cafe", "phone", "health", "fun", carry = true)
    budget("Мелкие траты", 700, Cycle.DAY, "transport", "cafe")
    budget("Развлечения", 1_500, Cycle.WEEK, "fun")
    budget("Одежда на год", 60_000, Cycle.YEAR, "clothes")
    budget("Всё остальное", 20_000, Cycle.MONTH, rest = true)

    suspend fun plan(type: OpType, sum: Int, key: String?, date: String, repeat: Repeat, note: String = "", to: Long? = null) = addScheduled(
        Scheduled(type = type, amount = sum.rub, accountId = card, toAccountId = to, categoryId = key?.let(::id), note = note, repeat = repeat, startDate = d(date), nextDate = null),
    )
    plan(OpType.EXPENSE, 32_000, "housing", "1.1.2027", Repeat.MONTH, "Аренда квартиры")
    plan(OpType.INCOME, 95_000, "salary", "5.1.2027", Repeat.MONTH)
    plan(OpType.TRANSFER, 15_000, null, "18.1.2027", Repeat.MONTH, to = credit)
    plan(OpType.EXPENSE, 399, "fun", "25.12.2026", Repeat.MONTH, "Музыка по подписке")
    setScheduledActive(snapshot().scheduled.last(), false)
    set(Keys.STARTED, true)
}

