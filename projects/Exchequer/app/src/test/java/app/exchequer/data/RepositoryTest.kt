package app.exchequer.data

import androidx.room.Room
import androidx.test.core.app.ApplicationProvider
import app.exchequer.domain.REPAID_GROUP
import app.exchequer.domain.byCategory
import app.exchequer.domain.byDay
import app.exchequer.domain.d
import app.exchequer.domain.plan
import app.exchequer.domain.rub
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.runBlocking
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.time.LocalDate

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = android.app.Application::class)
class RepositoryTest {
    private val today = d("24.12.2026")
    private val scope = CoroutineScope(Dispatchers.Default)
    private lateinit var db: AppDatabase
    private lateinit var repo: Repository

    @Before fun open() = runBlocking {
        db = Room.inMemoryDatabaseBuilder(ApplicationProvider.getApplicationContext(), AppDatabase::class.java).build()
        repo = Repository(db, scope, today)
        repo.prepare()
    }

    @After fun close() {
        scope.cancel()
        db.close()
    }

    /** Снимок, прочитанный прямо из базы: без ожидания потока. */
    private suspend fun ledger() = Ledger(repo.snapshot(), today)

    private suspend fun account(type: AccountType, start: Int = 0, edit: Account.() -> Account = { this }) =
        repo.createAccount(Account(type = type, name = type.name, icon = "wallet", color = 0, initialBalance = start.rub).edit())

    private suspend fun category(key: String) = ledger().categories.first { it.standardKey == key }

    @Test fun `стандартные категории создаются один раз`() = runBlocking {
        repo.prepare()
        assertEquals(Standard.categories.size, ledger().categories.size)
        assertEquals("Продукты", ledger().categories(CategoryKind.EXPENSE).first().name)
    }

    @Test fun `экран видит изменения через поток`() = runBlocking {
        val card = account(AccountType.DEBIT, 1_000)
        repo.save(OperationDraft(type = OpType.EXPENSE, date = today, amount = 300.rub, accountId = card, categoryId = category("food").id))
        val seen = repo.ledger.filterNotNull().first { it.operations.isNotEmpty() }
        assertEquals(700.rub, seen.states.getValue(card).balance)
    }

    @Test fun `перевод на кредитку записывается погашением, комиссия отдельным расходом`() = runBlocking {
        val card = account(AccountType.DEBIT, 50_000)
        val credit = account(AccountType.CREDIT_CARD, 40_000)
        val id = repo.save(OperationDraft(type = OpType.TRANSFER, date = today, amount = 20_000.rub, accountId = card, toAccountId = credit, commission = 100.rub))
        val (transfer, fee) = ledger().operations
        assertEquals(OpType.REPAYMENT, transfer.type)
        assertEquals(OpType.EXPENSE to category(Standard.FEES).id, fee.type to fee.categoryId)
        assertEquals(29_900.rub, ledger().states.getValue(card).balance)
        assertEquals(20_000.rub, ledger().states.getValue(credit).debt)

        repo.save(OperationDraft(id = id, type = OpType.TRANSFER, date = today, amount = 10_000.rub, accountId = card, toAccountId = credit))
        assertEquals("комиссию убрали при правке", 1, ledger().operations.size)
        repo.save(OperationDraft(id = id, type = OpType.TRANSFER, date = today, amount = 10_000.rub, accountId = card, toAccountId = credit, commission = 5.rub))
        repo.deleteOperation(id)
        assertEquals("комиссия удаляется вместе с переводом", 0, ledger().operations.size)
    }

    @Test fun `три способа завести кредит`() = runBlocking {
        val card = account(AccountType.DEBIT)
        fun loan() = Account(type = AccountType.LOAN, name = "Кредит", icon = "bank", color = 0, initialBalance = 100_000.rub)
        val onCard = repo.createAccount(loan(), LoanOrigin.ToAccount(card))
        val spent = repo.createAccount(loan(), LoanOrigin.Spent(category("household").id))
        val old = repo.createAccount(loan(), LoanOrigin.Earlier)
        val states = ledger().states
        assertEquals(listOf(100_000.rub, 100_000.rub, 100_000.rub), listOf(onCard, spent, old).map { states.getValue(it).debt })
        assertEquals(100_000.rub, states.getValue(card).balance)
        assertEquals("расход только у покупки в кредит", 100_000.rub, ledger().operations.filter { it.isSpending }.sumOf { it.amount })
    }

    @Test fun `запланированные исполняются за все пропущенные дни и предупреждают о нехватке`() = runBlocking {
        val card = account(AccountType.DEBIT, 1_000)
        val food = category("food").id
        val plan = Scheduled(
            type = OpType.EXPENSE, amount = 600.rub, accountId = card, categoryId = food, note = "Аренда",
            repeat = Repeat.DAY, startDate = d("25.12.2026"), nextDate = null,
        )
        assertTrue(repo.addScheduled(plan).isEmpty())
        assertEquals("до наступления даты плана в операциях нет", 0, ledger().operations.size)

        val done = repo.runDue(d("27.12.2026"))
        assertEquals(listOf("25.12.2026", "26.12.2026", "27.12.2026").map(::d), done.map { it.operation.date })
        assertEquals((-800).rub, ledger().states.getValue(card).balance)
        assertEquals("в минус счёт ушёл со второго списания", listOf(d("26.12.2026"), d("27.12.2026")), ledger().alerts.map { it.date })
        assertEquals("Аренда", ledger().alerts.first().title)
        assertEquals(d("28.12.2026"), ledger().scheduled.single().nextDate)
        assertTrue("повторный запуск ничего не дублирует", repo.runDue(d("27.12.2026")).isEmpty())
    }

    @Test fun `правка плана не меняет уже созданные операции`() = runBlocking {
        val card = account(AccountType.DEBIT, 1_000)
        repo.addScheduled(Scheduled(type = OpType.EXPENSE, amount = 100.rub, accountId = card, repeat = Repeat.DAY, startDate = d("25.12.2026"), nextDate = null))
        repo.runDue(d("25.12.2026"))
        repo.updateScheduled(ledger().scheduled.single().copy(amount = 500.rub))
        repo.runDue(d("26.12.2026"))
        assertEquals(listOf(100.rub, 500.rub), ledger().operations.map { it.amount })
    }

    @Test fun `разовая запланированная операция исполняется и исчезает из списка`() = runBlocking {
        val card = account(AccountType.DEBIT, 1_000)
        repo.addScheduled(Scheduled(type = OpType.INCOME, amount = 100.rub, accountId = card, startDate = d("25.12.2026"), nextDate = null))
        assertEquals(1, ledger().scheduled.size)
        repo.runDue(d("25.12.2026"))
        assertEquals(0, ledger().scheduled.size)
        assertEquals(1_100.rub, ledger().states.getValue(card).balance)
    }

    @Test fun `подписка с прошлой датой создаёт только выбранные операции`() = runBlocking {
        val card = account(AccountType.DEBIT, 1_000)
        val plan = Scheduled(type = OpType.EXPENSE, amount = 100.rub, accountId = card, repeat = Repeat.MONTH, startDate = d("1.10.2026"), nextDate = null)
        repo.addScheduled(plan, listOf(d("1.12.2026"), d("1.11.2026")))
        assertEquals(listOf(d("1.11.2026"), d("1.12.2026")), ledger().operations.map { it.date })
        assertEquals(d("1.1.2027"), ledger().scheduled.single().nextDate)
        assertTrue(ledger().alerts.isEmpty())
    }

    @Test fun `пауза не навёрстывает пропущенное`() = runBlocking {
        val card = account(AccountType.DEBIT, 1_000)
        repo.addScheduled(Scheduled(type = OpType.EXPENSE, amount = 100.rub, accountId = card, repeat = Repeat.WEEK, startDate = d("25.12.2026"), nextDate = null))
        repo.setScheduledActive(ledger().scheduled.single(), false)
        assertTrue(repo.runDue(d("10.1.2027")).isEmpty())
        repo.setToday(d("10.1.2027"))
        repo.setScheduledActive(ledger().scheduled.single(), true)
        assertEquals(d("15.1.2027"), ledger().scheduled.single().nextDate)
    }

    @Test fun `запланированное погашение само делит платёж на проценты и долг`() = runBlocking {
        val card = account(AccountType.DEBIT, 50_000)
        val credit = account(AccountType.CREDIT_CARD, 40_000) { copy(initialInterest = 2_000.rub, interestFirst = true) }
        repo.addScheduled(Scheduled(type = OpType.TRANSFER, amount = 20_000.rub, accountId = card, toAccountId = credit, startDate = d("25.12.2026"), nextDate = null))
        repo.runDue(d("25.12.2026"))
        val state = ledger().states.getValue(credit)
        assertEquals(22_000.rub to 0L, state.debt to state.interest)
        assertEquals(OpType.REPAYMENT, ledger().operations.single().type)
    }

    @Test fun `удаление счёта с остатком переводит деньги и останавливает планы`() = runBlocking {
        val old = account(AccountType.DEBIT, 5_000)
        val cash = account(AccountType.CASH, 100)
        repo.addScheduled(Scheduled(type = OpType.EXPENSE, amount = 1.rub, accountId = old, repeat = Repeat.DAY, startDate = d("25.12.2026"), nextDate = null))
        repo.archiveAccount(old, moveTo = cash)
        assertEquals(5_100.rub, ledger().states.getValue(cash).balance)
        assertEquals(5_100.rub, ledger().totals.single().balance)
        assertEquals(false, ledger().scheduled.single().active)
        repo.restoreAccount(old)
        assertEquals(2, ledger().liveAccounts.size)
    }

    @Test fun `новые условия бюджета не переписывают прошлые периоды`() = runBlocking {
        val food = category("food").id
        val billing = ledger().billing
        val terms = BudgetRule(budgetId = 0, validFrom = today, amount = 30_000.rub, cycle = Cycle.MONTH)
        val budget = Budget(name = "Питание", startDate = d("1.10.2026"))
        val id = repo.saveBudget(budget, terms, setOf(food), emptySet(), billing)
        repo.saveBudget(budget.copy(id = id, name = "Еда"), terms, setOf(food), emptySet(), billing)
        assertEquals("от смены названия условия не меняются", 1, repo.snapshot().rules.size)

        repo.saveBudget(budget.copy(id = id), terms.copy(amount = 40_000.rub), setOf(food), emptySet(), billing)
        repo.saveBudget(budget.copy(id = id), terms.copy(amount = 45_000.rub), setOf(food), emptySet(), billing)
        val rules = repo.snapshot().rules
        assertEquals("в пределах периода хранится только последняя правка", listOf(d("1.10.2026") to 30_000.rub, d("1.12.2026") to 45_000.rub), rules.map { it.validFrom to it.amount })
        assertEquals(2, repo.snapshot().links.size)
    }

    @Test fun `сброс категорий не трогает свои и возвращает удалённые`() = runBlocking {
        val cafe = category("cafe")
        repo.saveCategory(cafe.copy(name = "Кофейни", color = 1))
        repo.setCategoryArchived(category("food"), true)
        val own = repo.saveCategory(Category(kind = CategoryKind.EXPENSE, name = "Марки", color = 1, icon = "gift"))
        repo.reorderCategories(ledger().categories(CategoryKind.EXPENSE).map { it.id }.reversed())
        assertEquals(CategoryStatus.EDITED, category("cafe").status)

        repo.resetStandardCategories()
        val names = ledger().categories(CategoryKind.EXPENSE).map { it.name }
        assertEquals(listOf("Продукты", "Кафе", "Транспорт"), names.take(3))
        assertEquals("Марки", names.last())
        assertEquals(CategoryStatus.CUSTOM, ledger().category(own)!!.status)
    }

    @Test fun `резервная копия восстанавливает всё, кроме настроек телефона`() = runBlocking {
        val card = account(AccountType.DEBIT, 1_000)
        repo.save(OperationDraft(type = OpType.EXPENSE, date = today, amount = 1.rub, accountId = card, categoryId = category("food").id, note = "Хлеб; \"Бородинский\""))
        repo.set(Keys.BILLING_DAY, 15)
        repo.set(Keys.BACKUP_FOLDER, "папка-телефона")
        val copy = Backup.write(repo.snapshot())

        repo.set(Keys.BILLING_DAY, 3)
        repo.deleteOperation(1)
        repo.replaceAll(Backup.read(copy).data)
        val ledger = ledger()
        assertEquals("Хлеб; \"Бородинский\"", ledger.operations.single().note)
        assertEquals(15, ledger.prefs.billingDay)
        assertEquals("папка-телефона", ledger.prefs.backupFolder)
        assertTrue("папка телефона в копию не попадает", "папка-телефона" !in copy)
    }

    @Test fun `повреждённая копия отвергается`() = runBlocking<Unit> {
        val copy = Backup.write(repo.snapshot())
        assertThrows(BackupException::class.java) { Backup.read("привет") }
        assertThrows(BackupException::class.java) { Backup.read(copy.dropLast(20)) }
        assertThrows(BackupException::class.java) { Backup.read(copy.replace("\"format\":2", "\"format\":3")) }
        val broken = repo.snapshot().copy(operations = listOf(Operation(type = OpType.EXPENSE, date = today, amount = 1, accountId = 77)))
        assertThrows(BackupException::class.java) { Backup.read(Backup.write(broken)) }
    }

    @Test fun `выгрузка для Excel`() = runBlocking {
        val card = account(AccountType.DEBIT, 1_000) { copy(name = "Карта") }
        repo.save(OperationDraft(type = OpType.EXPENSE, date = today, amount = 1_234_50, accountId = card, categoryId = category("food").id, note = "Хлеб; \"Бородинский\""))
        val lines = Csv.write(ledger()).trim().lines()
        assertEquals("24.12.2026;Расход;Продукты;Карта;1234,50;RUB;;;;;\"Хлеб; \"\"Бородинский\"\"\"", lines[1])
        assertEquals('\uFEFF', Csv.write(ledger()).first())
    }

    @Test fun `корректировка и проценты`() = runBlocking {
        val credit = account(AccountType.CREDIT_CARD, 1_000)
        repo.accrueInterest(credit, 500.rub, today)
        repo.adjust(credit, principal = -100.rub, interest = -200.rub)
        val state = ledger().states.getValue(credit)
        assertEquals(900.rub to 300.rub, state.debt to state.interest)
        assertEquals("расходом считаются только проценты", 500.rub, ledger().operations.filter { it.isSpending }.sumOf { it.amount })
        assertNull(ledger().operations.last().categoryId)
    }

    @Test fun `погашение входит в расходы на Финансах, но не в бюджеты`() = runBlocking {
        val card = account(AccountType.DEBIT, 50_000)
        val credit = account(AccountType.CREDIT_CARD, 0)
        val loan = account(AccountType.LOAN, 100_000)
        val food = category("food").id
        repo.save(OperationDraft(type = OpType.EXPENSE, date = today, amount = 5_000.rub, accountId = credit, categoryId = food))
        repo.save(OperationDraft(type = OpType.TRANSFER, date = today, amount = 5_000.rub, accountId = card, toAccountId = credit))
        repo.save(OperationDraft(type = OpType.TRANSFER, date = today, amount = 700.rub, accountId = credit, toAccountId = loan))
        repo.saveBudget(Budget(name = "Еда", startDate = d("1.12.2026")), BudgetRule(budgetId = 0, validFrom = today, amount = 9_000.rub, cycle = Cycle.MONTH), setOf(food), emptySet(), ledger().billing)

        val ledger = ledger()
        val sums = byCategory(ledger.operations) { ledger.groupOf(it, CategoryKind.EXPENSE) }
        assertEquals("купил на 5 000 и погасил 5 000", 10_000.rub, sums.sumOf { it.sum })
        assertEquals("перевод с кредитки на кредит расходом не считается", mapOf(food to 5_000.rub, REPAID_GROUP to 5_000.rub), sums.associate { it.categoryId to it.sum })
        assertEquals(listOf(0.5, 0.5), sums.map { it.share })
        assertEquals(10_000.rub, byDay(ledger.operations, ledger::isExpense).getValue(today).spent)
        assertEquals("бюджет видит только покупку", 5_000.rub, ledger.engine.views(ledger.period).single().periodSpent)
        assertEquals(emptyList<Any>(), byCategory(ledger.operations) { ledger.groupOf(it, CategoryKind.INCOME) })
    }

    private suspend fun budget(name: String, sum: Int, vararg keys: String, edit: BudgetRule.() -> BudgetRule = { this }): Long = repo.saveBudget(
        Budget(name = name, startDate = d("1.12.2026")), BudgetRule(budgetId = 0, validFrom = today, amount = sum.rub, cycle = Cycle.MONTH).edit(),
        keys.map { category(it).id }.toSet(), emptySet(), ledger().billing,
    )

    @Test fun `в копии прошлой версии один тумблер переноса становится двумя`() = runBlocking {
        budget("Еда", 1_000, "food") { copy(carryOver = true) }
        val old = Backup.write(repo.snapshot()).replace("\"format\":2", "\"format\":1").replace("\"carryDebt\":false,", "")
        assertTrue("в старой копии такого поля нет", "carryDebt" !in old)
        val rule = Backup.read(old).data.rules.single()
        assertEquals(true to true, rule.carryOver to rule.carryDebt)
    }

    @Test fun `передача остатка сохраняется, копия без получателя отвергается`() = runBlocking {
        val trip = budget("Отпуск", 0, "travel") { copy(onlyReceived = true, carryOver = true) }
        budget("Еда", 1_000, "food") { copy(passTo = listOf(Share(trip))) }
        val snapshot = repo.snapshot()
        assertEquals(snapshot, Backup.read(Backup.write(snapshot)).data.copy(settings = snapshot.settings))
        val broken = snapshot.copy(budgets = snapshot.budgets.filter { it.id != trip }, rules = snapshot.rules.filter { it.budgetId != trip })
        assertThrows(BackupException::class.java) { Backup.read(Backup.write(broken)) }
        assertEquals("Отпуск", ledger().engine.givers(trip).single().let { ledger().engine.plan(it.rule()).budget.name })
    }

    private fun app.exchequer.domain.BudgetPlan.rule() = rules.last().rule.passTo.single().budgetId

    @Test fun `время в архиве бюджет не копит и не передаёт`() = runBlocking {
        val trip = budget("Отпуск", 0, "travel") { copy(onlyReceived = true, carryOver = true) }
        val food = budget("Еда", 1_000, "food") { copy(passTo = listOf(Share(trip))) }
        fun plan(id: Long, data: Ledger) = data.engine.plans.first { it.budget.id == id }
        suspend fun saved() = ledgerAt(repo.today).let { it.engine.view(plan(trip, it), it.period)!!.cycle.limit }

        repo.setToday(d("10.1.2027"))
        assertEquals("декабрь прошёл без трат", 1_000.rub, saved())
        repo.setBudgetArchived(plan(food, ledgerAt(repo.today)).budget, true, ledger().billing)
        repo.setToday(d("20.4.2027"))
        assertEquals("удалённый бюджет больше ничего не передал", 1_000.rub, saved())
        repo.setBudgetArchived(plan(food, ledgerAt(repo.today)).budget, false, ledger().billing)
        assertEquals("за месяцы в архиве остатков нет", 1_000.rub, saved())
        repo.setToday(d("5.5.2027"))
        assertEquals("апрель снова передал свою тысячу", 2_000.rub, saved())
    }

    private suspend fun ledgerAt(date: LocalDate) = Ledger(repo.snapshot(), date)

    @Test fun `порядок бюджетов меняется только у переставленных`() = runBlocking {
        val ids = listOf("А", "Б", "В", "Г").map { budget(it, 100, "food") }
        val (a, b, c, last) = ids
        assertEquals(4, ids.size)
        repo.reorderBudgets(listOf(last, a))
        assertEquals("«Г» и «А» поменялись местами, «Б» и «В» на своих", listOf(last, b, c, a), ledger().engine.plans.map { it.budget.id })
        repo.reorderBudgets(listOf(c, last, b, a))
        assertEquals(listOf(c, last, b, a), ledger().engine.plans.map { it.budget.id })
    }

    /** Дневной бюджет на 1 000 ₽ с 1 декабря, сегодня 24-е. Тратили только первого числа: 400 ₽. */
    private suspend fun daily(edit: BudgetRule.() -> BudgetRule = { this }, vararg keys: String = arrayOf("food")): Long {
        val card = account(AccountType.DEBIT, 90_000)
        repo.save(OperationDraft(type = OpType.EXPENSE, date = d("1.12.2026"), amount = 400.rub, accountId = card, categoryId = category("food").id))
        return budget("День", 1_000, *keys) { copy(cycle = Cycle.DAY).edit() }
    }

    private suspend fun change(id: Long, start: LocalDate? = null, edit: BudgetRule.() -> BudgetRule) {
        val plan = ledger().engine.plan(id)
        repo.saveBudget(plan.budget.copy(startDate = start ?: plan.budget.startDate), plan.rules.last().rule.edit(), plan.rules.last().included, emptySet(), ledger().billing)
    }

    private suspend fun limit(id: Long, date: String = "24.12.2026"): Long = ledgerAt(d(date)).let { it.engine.view(it.engine.plan(id), it.period)!!.cycle.limit }

    @Test fun `новый дневной бюджет с переносом копит с даты начала`() = runBlocking {
        assertEquals("24 дня по тысяче минус 400", 23_600.rub, limit(daily({ copy(carryOver = true) })))
    }

    @Test fun `перенос, включённый у готового дневного бюджета, считает дни с начала расчётного периода`() = runBlocking {
        val id = daily()
        assertEquals(1_000.rub, limit(id))
        change(id) { copy(carryOver = true) }
        assertEquals(23_600.rub, limit(id))
        change(id) { copy(amount = 2_000.rub) }
        assertEquals("новый лимит действует с сегодня, накопленное не меняется", 24_600.rub, limit(id))
        change(id) { copy(carryOver = false) }
        assertEquals(2_000.rub, limit(id))
    }

    @Test fun `месячный бюджет, ставший дневным, копит с начала расчётного периода`() = runBlocking {
        val id = daily({ copy(cycle = Cycle.MONTH, amount = 30_000.rub) })
        change(id) { copy(cycle = Cycle.DAY, amount = 1_000.rub, carryOver = true) }
        assertEquals(23_600.rub, limit(id))
    }

    @Test fun `новая дата начала пересчитывает бюджет с неё`() = runBlocking {
        val id = daily()
        change(id, start = d("20.12.2026")) { copy(carryOver = true) }
        assertEquals("пять дней с 20-го по 24-е", 5_000.rub, limit(id))
        change(id, start = d("25.11.2026")) { this }
        assertEquals("30 дней с 25 ноября минус 400", 29_600.rub, limit(id))
    }

    @Test fun `прошлые расчётные периоды при правке не меняются`() = runBlocking {
        val id = daily()
        change(id, start = d("1.11.2026")) { this }
        change(id) { copy(carryOver = true) }
        assertEquals("ноябрь закрыт без переноса", 1_000.rub, limit(id, "30.11.2026"))
        assertEquals("и в декабрь ничего не отдал", 23_600.rub, limit(id))
    }

    @Test fun `недельный бюджет на стыке месяцев считает неделю целиком`() = runBlocking {
        // 1 декабря 2026 вторник: неделя началась 30 ноября.
        val id = daily({ copy(cycle = Cycle.WEEK, amount = 7_000.rub) })
        change(id, start = d("1.11.2026")) { this }
        val card = ledger().accounts.first().id
        repo.save(OperationDraft(type = OpType.EXPENSE, date = d("30.11.2026"), amount = 600.rub, accountId = card, categoryId = category("food").id))
        change(id) { copy(carryOver = true) }
        assertEquals("три недели по 7 000 и текущая, минус 600 и 400", 27_000.rub, limit(id))
        assertEquals("на прошлой неделе ноября переноса не было", 7_000.rub, limit(id, "29.11.2026"))
    }

    /** Что лежало в базе версии 1.1: каждая правка действовала с того дня, когда её сделали. */
    private suspend fun oldRules(id: Long, vararg rules: Pair<String, BudgetRule.() -> BudgetRule>) {
        val first = ledger().engine.plan(id).rules.first()
        val dao = db.dao()
        dao.deleteLinksFrom(id, LocalDate.MIN)
        dao.deleteRulesFrom(id, LocalDate.MIN)
        for ((date, edit) in rules) {
            val rule = dao.add(first.rule.edit().copy(id = 0, validFrom = d(date)))
            dao.addLinks(first.included.map { BudgetCategory(rule, it) })
        }
    }

    @Test fun `переносы, включённые в старой версии, пересчитываются один раз`() = runBlocking {
        val id = daily()
        oldRules(id, "1.12.2026" to { this }, "24.12.2026" to { copy(carryOver = true, carryDebt = true) })
        assertEquals("так показывала версия 1.1", 1_000.rub, limit(id))
        repo.prepare()
        assertEquals("без отметки ничего не меняется", 1_000.rub, limit(id))
        repo.set(Keys.RECOUNT_CARRY, true)
        repo.prepare()
        assertEquals(23_600.rub, limit(id))
        assertTrue("отметка снята", repo.snapshot().settings.none { it.key == Keys.RECOUNT_CARRY })
        val once = repo.snapshot()
        repo.prepare()
        assertEquals(once, repo.snapshot())
    }

    @Test fun `при пересчёте лимиты прошедших дней остаются своими`() = runBlocking {
        val id = daily()
        oldRules(
            id, "1.12.2026" to { copy(cycle = Cycle.MONTH, amount = 30_000.rub) }, "10.12.2026" to { this },
            "20.12.2026" to { copy(amount = 2_000.rub, carryOver = true, carryDebt = true) },
        )
        repo.set(Keys.RECOUNT_CARRY, true)
        repo.prepare()
        assertEquals("19 дней по 1 000, пять по 2 000, минус 400", 28_600.rub, limit(id))
    }

    @Test fun `бюджеты без переноса при обновлении не трогаются`() = runBlocking {
        val id = daily()
        oldRules(id, "1.12.2026" to { this }, "20.12.2026" to { copy(amount = 2_000.rub) })
        val before = repo.snapshot().rules
        repo.set(Keys.RECOUNT_CARRY, true)
        repo.prepare()
        assertEquals(before, repo.snapshot().rules)
    }

    @Test fun `восстановленная копия версии 1_1 пересчитывает переносы`() = runBlocking {
        val id = daily()
        oldRules(id, "1.12.2026" to { this }, "24.12.2026" to { copy(carryOver = true) })
        val old = Backup.write(repo.snapshot()).replace("\"format\":2", "\"format\":1")
        repo.replaceAll(Backup.read(old).data)
        assertEquals(23_600.rub, limit(id))
        assertTrue(repo.snapshot().settings.none { it.key == Keys.RECOUNT_CARRY })
    }
}
