package app.exchequer.data

import androidx.room.Room
import androidx.test.core.app.ApplicationProvider
import app.exchequer.domain.REPAID_GROUP
import app.exchequer.domain.byCategory
import app.exchequer.domain.byDay
import app.exchequer.domain.d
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
        assertThrows(BackupException::class.java) { Backup.read(copy.replace("\"format\":1", "\"format\":2")) }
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
}
