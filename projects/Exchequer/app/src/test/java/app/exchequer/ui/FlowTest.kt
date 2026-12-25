package app.exchequer.ui

import android.app.Application
import android.view.inputmethod.EditorInfo
import androidx.activity.ComponentActivity
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.assertIsNotFocused
import androidx.compose.ui.test.assertTextEquals
import androidx.compose.ui.test.click
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onLast
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipe
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.unit.dp
import androidx.room.Room
import androidx.test.core.app.ApplicationProvider
import app.exchequer.data.AccountType
import app.exchequer.data.AppDatabase
import app.exchequer.data.Budget
import app.exchequer.data.BudgetRule
import app.exchequer.data.CategoryKind
import app.exchequer.data.Cycle
import app.exchequer.data.Ledger
import app.exchequer.data.OpType
import app.exchequer.data.OperationDraft
import app.exchequer.data.Repository
import app.exchequer.data.Share
import app.exchequer.domain.d
import app.exchequer.domain.rub
import app.exchequer.system.spentToday
import app.exchequer.ui.accounts.template
import com.github.takahirom.roborazzi.ExperimentalRoborazziApi
import com.github.takahirom.roborazzi.captureScreenRoboImage
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.cancel
import kotlinx.coroutines.runBlocking
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** Проходит приложение как пользователь: нажатиями, от первого запуска, с настоящей базой и навигацией. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], qualifiers = "ru-rRU-w411dp-h891dp-420dpi", application = Application::class)
class FlowTest {
    @get:Rule val rule = createAndroidComposeRule<ComponentActivity>()
    private val scope = CoroutineScope(Dispatchers.Default)
    private lateinit var db: AppDatabase
    private lateinit var repo: Repository

    @Before fun open() = runBlocking {
        db = Room.inMemoryDatabaseBuilder(ApplicationProvider.getApplicationContext(), AppDatabase::class.java).build()
        repo = Repository(db, scope, TODAY)
        repo.prepare()
        val actions = Actions(repo, scope)
        rule.setContent {
            val data by repo.ledger.collectAsState()
            data?.let { AppFrame(it, actions) { AppRoot() } }
        }
    }

    @After fun close() {
        scope.cancel()
        db.close()
    }

    private fun data() = runBlocking { Ledger(repo.snapshot(), TODAY) }

    private fun waitFor(text: String) = rule.waitUntil(8_000) {
        rule.onAllNodes(hasText(text) or hasContentDescription(text)).fetchSemanticsNodes().isNotEmpty()
    }

    /** Нажимает на текст или подпись. [last]: последнее совпадение, например кнопка диалога поверх экрана. */
    private fun tap(text: String, last: Boolean = false) {
        waitFor(text)
        val nodes = rule.onAllNodes(hasText(text) or hasContentDescription(text))
        val node = if (last) nodes.onLast() else nodes.onFirst()
        runCatching { node.performScrollTo() }
        node.performClick()
        rule.waitForIdle()
    }

    private fun type(sum: String) = sum.forEach { tap(if (it == ',') "Запятая" else it.toString()) }
    private fun write(field: String, text: String) = rule.onNode(hasSetTextAction() and hasContentDescription(field)).performTextInput(text)

    /**
     * Пишет в поле с фокусом, как настоящая клавиатура: недописанное слово остаётся черновиком (подчёркнуто).
     * Теряя фокус, поле присылает черновик ещё раз, и он не должен затереть выбранную подсказку.
     */
    private fun draft(text: String) {
        rule.runOnUiThread { rule.activity.window.decorView.findFocus().onCreateInputConnection(EditorInfo())!!.setComposingText(text, 1) }
        rule.waitForIdle()
    }

    @OptIn(ExperimentalRoborazziApi::class)
    private fun shot(name: String) {
        rule.waitForIdle()
        captureScreenRoboImage("build/shots/flow-$name.png")
    }

    private fun start() {
        tap("Сколько сейчас"); type("3000"); tap("Готово")
        tap("Начать")
        waitFor("Финансы")
    }

    @Test fun `первый запуск, расход, правка и удаление`() {
        start()
        assertEquals(listOf("Наличные", "Дебетовая карта"), data().accounts.map { it.name })
        shot("empty")

        tap("Добавить операцию"); tap("Продукты")
        waitFor("Укажите сумму операции")
        type("1200"); tap("Плюс"); type("50,5")
        waitFor("Выберите счёт списания"); tap("Выберите счёт списания"); tap("Наличные", last = true)
        write("Примечания", "Рынок")
        tap("Добавить операцию", last = true)
        waitFor("1 250,50 ₽".replace(' ', '\u00A0'))
        assertEquals(1_250_50L to "Рынок", data().operations.single().let { it.amount to it.note })
        assertEquals(1_749_50L, data().states.values.first { it.account.name == "Наличные" }.balance)
        shot("after-expense")

        tap("Дни"); waitFor("24 декабря"); tap("Продукты"); waitFor("Расход")
        tap("Удалить операцию"); tap("Удалить", last = true)
        waitFor("Расходов пока нет")
        assertEquals(0, data().operations.size)
    }

    @Test fun `кредитка, проценты и погашение с вопросом`() {
        start()
        tap("Счета"); tap("Добавить счёт")
        tap("Тип счёта"); tap("Кредитная карта", last = true)
        tap("Укажите кредитный лимит"); type("300000"); tap("Готово")
        tap("Текущий долг"); type("40000"); tap("Готово")
        shot("credit-editor")
        tap("Сохранить счёт")
        waitFor("Долг 40 000 ₽".replace(' ', '\u00A0').replaceFirst('\u00A0', ' '))
        tap("Кредитная карта"); tap("Начислить проценты"); type("2000"); tap("Готово")
        waitFor("42 000 ₽".replace(' ', '\u00A0'))
        val credit = data().accounts.last().id
        assertEquals(260_000.rub, data().states.getValue(credit).available)

        tap("Погасить"); tap("Откуда"); tap("Наличные", last = true)
        type("1500"); tap("Погасить", last = true)
        waitFor("Что гасить в первую очередь?"); shot("ask-interest")
        tap("Проценты", last = true)
        waitFor("Начислить проценты")
        val state = data().states.getValue(credit)
        assertEquals(40_000.rub to 500.rub, state.debt to state.interest)
        assertEquals(OpType.REPAYMENT, data().operations.last().type)
        assertEquals(true, data().accounts.last().interestFirst)
        shot("credit-card")
    }

    @Test fun `бюджет через редактор`() {
        start()
        tap("Меню"); tap("Бюджеты", last = true); tap("Создать бюджет")
        tap("Нажмите, чтобы изменить"); type("30000"); tap("Готово")
        write("Название", "Питание")
        tap("Продукты"); tap("Кафе")
        tap("Сохранить")
        waitFor("Питание")
        shot("budget-saved")
        val plan = data().engine.plans.single()
        assertEquals("Питание" to 30_000.rub, plan.budget.name to plan.rules.single().rule.amount)
        assertEquals(2, plan.rules.single().included.size)
    }

    @Test fun `повтор с прошлой датой спрашивает о пропущенных днях`() {
        start()
        tap("Добавить операцию"); tap("Жильё"); type("500")
        tap("Выберите счёт списания"); tap("Наличные", last = true)
        tap("Повтор"); tap("Каждый день"); tap("Готово")
        tap("Дата"); waitFor("Выбрать")
        // 21 декабря: четыре даты, включая сегодняшнюю.
        rule.onAllNodesWithText("21", substring = true).onFirst().performClick(); tap("Выбрать")
        tap("Добавить операцию", last = true)
        waitFor("Часть дат уже прошла"); shot("past-dates")
        tap("22 декабря"); tap("Создать", last = true)
        waitFor("Финансы")
        rule.waitUntil(5_000) { data().scheduled.isNotEmpty() }
        assertEquals(listOf(21, 23, 24), data().operations.map { it.date.dayOfMonth })
        assertEquals(TODAY.plusDays(1), data().scheduled.single().nextDate)
    }

    @Test fun `удаление счёта предлагает перевести остаток`() {
        start()
        tap("Счета"); tap("Наличные"); tap("Редактировать счёт"); tap("Удалить счёт")
        waitFor("Куда перевести остаток?"); shot("delete-account")
        tap("Удалить", last = true)
        waitFor("Вернуть из архива")
        assertEquals(listOf("Дебетовая карта"), data().liveAccounts.map { it.name })
        assertEquals(3_000.rub, data().states.values.first { it.account.name == "Дебетовая карта" }.balance)
        assertEquals(OpType.TRANSFER, data().operations.single().type)
    }

    @Test fun `удалённая категория уходит в архив и возвращается сбросом`() {
        start()
        tap("Добавить операцию"); tap("Настройки"); tap("Удалить Кафе"); tap("Удалить", last = true)
        rule.waitUntil(5_000) { data().categories.first { it.standardKey == "cafe" }.archived }
        shot("category-archived")
        tap("Сброс категорий"); tap("Сбросить категории по умолчанию"); tap("Сбросить", last = true)
        rule.waitUntil(5_000) { !data().categories.first { it.standardKey == "cafe" }.archived }
    }

    @Test fun `все невыбранные категории можно снимать и возвращать`() {
        start()
        tap("Меню"); tap("Бюджеты", last = true); tap("Создать бюджет")
        tap("Нажмите, чтобы изменить"); type("500"); tap("Готово")
        write("Название", "Прочее")
        tap("Все невыбранные категории"); tap("Кафе"); tap("Транспорт"); tap("Транспорт"); tap("Продукты"); tap("Продукты")
        tap("Сохранить")
        rule.waitUntil(5_000) { data().engine.plans.isNotEmpty() }
        val rule = data().engine.plans.single().rules.single()
        val names = { ids: Set<Long> -> ids.map { data().category(it)!!.name } }
        assertEquals(listOf("Кафе"), names(rule.excluded))
        assertEquals(emptyList<String>(), names(rule.included))
    }

    @Test fun `перевод между валютами спрашивает обе суммы`() {
        start()
        tap("Счета"); tap("Добавить счёт"); tap("Валюта"); tap("USD $")
        tap("Сохранить счёт")
        rule.waitUntil(5_000) { data().accounts.size == 3 }
        tap("Добавить операцию"); tap("Переводы"); tap("Откуда"); tap("Наличные", last = true)
        tap("Куда"); tap("0 $".replace(' ', '\u00A0'), last = true)
        type("900"); waitFor("Укажите сумму зачисления"); tap("Укажите сумму зачисления"); type("10")
        shot("two-currencies")
        tap("Перевести")
        rule.waitUntil(5_000) { data().operations.isNotEmpty() }
        val transfer = data().operations.single()
        assertEquals(900.rub to 10.rub, transfer.amount to transfer.toAmount)
        assertEquals(listOf(2_100.rub, 10.rub), data().totals.map { it.balance })
    }

    @Test fun `поиск находит по примечанию`() {
        start()
        tap("Добавить операцию"); tap("Продукты"); type("77")
        tap("Выберите счёт списания"); tap("Наличные", last = true)
        write("Примечания", "Хлеб бородинский"); tap("Добавить операцию", last = true)
        waitFor("Финансы"); tap("Поиск"); write("Что искать", "ХЛЕБ")
        waitFor("Хлеб бородинский")
        write("Что искать", " нет такого"); waitFor("Ничего не нашлось")
    }

    @Test fun `категории переставляются пальцем`() {
        start()
        tap("Добавить операцию"); tap("Настройки"); waitFor("Переместить Продукты")
        fun drag(name: String, rows: Float) {
            rule.onAllNodes(hasContentDescription("Переместить $name")).onFirst().performTouchInput {
                down(center)
                repeat(20) { moveBy(Offset(0f, rows * 64.dp.toPx() / 20)) }
                up()
            }
            rule.waitForIdle()
        }
        fun top(n: Int) = data().categories.filter { !it.archived && it.kind == CategoryKind.EXPENSE }.take(n).map { it.name }
        // Небольшой запас, чтобы пройти порог начала перетаскивания.
        drag("Продукты", 2.3f)
        rule.waitUntil(5_000) { top(1) != listOf("Продукты") }
        assertEquals(listOf("Кафе", "Транспорт", "Продукты", "Автомобиль"), top(4))
        drag("Автомобиль", -3.3f)
        rule.waitUntil(5_000) { top(1) == listOf("Автомобиль") }
        assertEquals(listOf("Автомобиль", "Кафе", "Транспорт", "Продукты"), top(4))
        shot("reordered")
    }

    /** Готовые операции, чтобы не набирать их нажатиями. */
    private fun spend(vararg notes: Pair<String, String>) = runBlocking {
        val account = data().accounts.first { it.name == "Наличные" }.id
        for ((key, note) in notes) repo.save(
            OperationDraft(type = OpType.EXPENSE, date = TODAY, amount = 10.rub, accountId = account, categoryId = data().categories.first { it.standardKey == key }.id, note = note),
        )
    }

    private fun gone(text: String) = rule.waitUntil(5_000) { rule.onAllNodes(hasText(text)).fetchSemanticsNodes().isEmpty() }

    @Test fun `подсказки к примечанию сужаются и подставляются`() {
        start()
        spend(
            "food" to "Рынок", "food" to "Рынок", "food" to "Рынок", "food" to "Рыба", "food" to "Рыба", "food" to "рыба",
            "food" to "Пекарня", "food" to "Пекарня", "cafe" to "Рыночная столовая", "cafe" to "Рыночная столовая", "cafe" to "Рыночная столовая",
        )
        tap("Добавить операцию"); tap("Продукты"); type("5")
        // Нажимаем на подпись, а не на строку ввода: отзываться должна вся карточка.
        rule.onNode(hasText("Примечания")).performScrollTo().performClick()
        waitFor("Рынок"); waitFor("рыба"); shot("notes-all")
        assertEquals("два повтора не предлагаются", 0, rule.onAllNodes(hasText("Пекарня")).fetchSemanticsNodes().size)
        assertEquals("чужая категория не предлагается", 0, rule.onAllNodes(hasText("Рыночная столовая")).fetchSemanticsNodes().size)
        write("Примечания", "рын")
        gone("рыба"); shot("notes-narrow")
        tap("Рынок")
        tap("Выберите счёт списания"); tap("Наличные", last = true)
        tap("Добавить операцию", last = true)
        rule.waitUntil(5_000) { data().operations.size == 12 }
        assertEquals("Рынок", data().operations.last().note)
    }

    @Test fun `погашение видно в сумме, в категориях и в дне`() {
        start()
        spend("food" to "")
        val nbsp = { text: String -> text.replace(' ', '\u00A0') }
        runBlocking {
            val cash = data().accounts.first { it.name == "Наличные" }.id
            val credit = repo.createAccount(AccountType.CREDIT_CARD.template().copy(initialBalance = 2_000.rub, creditLimit = 9_000.rub))
            repo.save(OperationDraft(type = OpType.EXPENSE, date = TODAY, amount = 300.rub, accountId = credit, categoryId = data().categories.first { it.standardKey == "cafe" }.id))
            repo.save(OperationDraft(type = OpType.TRANSFER, date = TODAY, amount = 1_000.rub, accountId = cash, toAccountId = credit))
        }
        waitFor(nbsp("1 310 ₽")); waitFor("Погашение долгов"); waitFor("Из них в долг")
        shot("repaid")
        tap("Погашение долгов"); waitFor("Наличные → Кредитная карта")
        tap("Дни"); waitFor("24 декабря"); waitFor(nbsp("−1 000 ₽")); shot("repaid-days")
        val today = data().spentToday()
        assertEquals(nbsp("1 310 ₽") to nbsp("1 000 ₽"), today.spent to today.repaid)
        tap("Настройки"); tap("Фильтры"); tap("Погашение долгов", last = true); shot("repaid-filter"); tap("Сбросить фильтры")
    }

    /** Android 8 после clearFocus() сам возвращает фокус полю: клавиатура оставалась поверх калькулятора. */
    @Test @Config(sdk = [26, 35]) fun `примечание отпускает фокус, курсор встаёт в конец`() {
        start()
        spend("food" to "Рынок", "food" to "Рынок", "food" to "Рынок")
        tap("Добавить операцию"); tap("Продукты"); type("5")
        tap("Выберите счёт списания"); tap("Наличные", last = true)
        val note = rule.onNode(hasSetTextAction() and hasContentDescription("Примечания"))
        // Верхний край подписи, подальше от текста: на нажатие по нему Robolectric падает, показывая лупу курсора.
        fun tapLabel() = rule.onNode(hasText("Примечания")).performScrollTo().performTouchInput { click(topLeft) }
        tapLabel(); note.assertIsFocused()
        draft("ры")
        tap("Рынок"); note.assertIsNotFocused()
        note.assertTextEquals("Рынок")
        tapLabel(); note.assertIsFocused()
        assertEquals(TextRange("Рынок".length), note.fetchSemanticsNode().config[SemanticsProperties.TextSelectionRange])
        tap("5 ₽".replace(' ', '\u00A0')); waitFor("Плюс"); note.assertIsNotFocused()
    }

    /** Держит карточку, ведёт на [by] точек и отпускает. */
    private fun holdAndDrag(text: String, by: Float) {
        waitFor(text)
        rule.waitForIdle()
        rule.mainClock.autoAdvance = false
        val node = rule.onAllNodes(hasText(text)).onFirst()
        node.performTouchInput { down(center) }
        rule.mainClock.advanceTimeBy(700)
        repeat(20) {
            rule.onAllNodes(isRoot()).onFirst().performTouchInput { moveBy(Offset(0f, by / 20)) }
            rule.mainClock.advanceTimeByFrame()
        }
        rule.onAllNodes(isRoot()).onFirst().performTouchInput { up() }
        rule.mainClock.autoAdvance = true
        rule.waitForIdle()
    }

    private fun plan(name: String) = data().engine.plans.first { it.budget.name == name }

    @Test fun `остаток передаётся другому бюджету`() {
        start()
        tap("Меню"); tap("Бюджеты", last = true); tap("Создать бюджет")
        write("Название", "Отпуск"); tap("Путешествия"); tap("Только на остатках"); shot("budget-remains")
        tap("Сохранить")
        rule.waitUntil(5_000) { data().engine.plans.size == 1 }
        waitFor("Остатки других: 0 ₽".replace("0 ₽", "0\u00A0₽"))

        // Цифры, которых нет на экране под панелью: там стоят счётчики бюджетов у категорий.
        tap("Создать бюджет"); tap("Нажмите, чтобы изменить"); type("5000"); tap("Готово")
        write("Название", "Еда"); tap("Продукты")
        tap("Передавать остаток"); waitFor("Кому передавать остаток"); tap("Отпуск", last = true); shot("budget-receiver"); tap("Готово", last = true)
        waitFor("Кому"); shot("budget-passes")
        tap("Сохранить")
        rule.waitUntil(5_000) { data().engine.plans.size == 2 }
        val food = plan("Еда").rules.single().rule
        val trip = plan("Отпуск").rules.single().rule
        assertEquals(listOf(Share(plan("Отпуск").budget.id)) to false, food.passTo to food.carryOver)
        assertEquals("свой лимит не нужен, полученное копится", true to true, trip.onlyReceived to trip.carryOver)
        val february = runBlocking { Ledger(repo.snapshot(), d("5.2.2027")) }
        assertEquals("за декабрь и январь накопилось по пять тысяч", 10_000.rub, february.engine.view(february.engine.plans.first { it.budget.name == "Отпуск" }, february.period)!!.cycle.limit)

        tap("Отпуск"); waitFor("Сюда передают остаток: «Еда»"); tap("Отмена")
    }

    @Test fun `остаток раздаётся нескольким ползунками, вместе всегда сто процентов`() {
        start()
        runBlocking {
            for (name in listOf("Еда", "Отпуск", "Подарки", "Ремонт")) repo.saveBudget(
                Budget(name = name, startDate = d("1.12.2026")), BudgetRule(budgetId = 0, validFrom = TODAY, amount = 1_000.rub, cycle = Cycle.MONTH),
                setOf(data().categories.first().id), emptySet(), data().billing,
            )
        }
        fun percents() = plan("Еда").rules.last().rule.passTo.map { it.percent }
        fun shown(name: String) = rule.onNode(SemanticsMatcher.keyIsDefined(SemanticsActions.SetProgress) and hasContentDescription("Доля «$name»"))
            .fetchSemanticsNode().config[SemanticsProperties.ProgressBarRangeInfo].current.toInt()
        fun slide(name: String, to: Float) {
            rule.onNode(SemanticsMatcher.keyIsDefined(SemanticsActions.SetProgress) and hasContentDescription("Доля «$name»")).performSemanticsAction(SemanticsActions.SetProgress) { it(to) }
            rule.waitForIdle()
        }

        tap("Бюджеты"); tap("Еда"); tap("Передавать остаток")
        for (name in listOf("Ремонт", "Отпуск", "Подарки")) tap(name, last = true)
        tap("Готово", last = true); waitFor("3 бюджета".replace(' ', '\u00A0')); waitFor("Отпуск, Подарки, Ремонт")
        assertTrue("без настройки поровну", rule.onAllNodes(hasText("получит «Отпуск»", substring = true)).fetchSemanticsNodes().isNotEmpty())
        tap("Сохранить")
        rule.waitUntil(5_000) { plan("Еда").rules.last().rule.passTo.size == 3 }
        assertEquals(listOf(null, null, null), percents())

        tap("Еда"); tap("По процентам")
        assertEquals(listOf(34, 33, 33), listOf("Отпуск", "Подарки", "Ремонт").map(::shown))
        slide("Отпуск", 50f)
        assertEquals("двигаешь один, сдвигаются остальные", listOf(50, 25, 25), listOf("Отпуск", "Подарки", "Ремонт").map(::shown))
        tap("Закрепить долю «Отпуск»"); slide("Подарки", 100f); shot("shares-limit")
        assertEquals("дальше закреплённых 50 не пускает", listOf(50, 50, 0), listOf("Отпуск", "Подарки", "Ремонт").map(::shown))
        slide("Подарки", 30f)
        assertEquals("«Отпуск» под замком стоит", listOf(50, 30, 20), listOf("Отпуск", "Подарки", "Ремонт").map(::shown))
        tap("По процентам")
        assertEquals("повторное нажатие ничего не сбросило", listOf(50, 30, 20), listOf("Отпуск", "Подарки", "Ремонт").map(::shown))
        tap("Открыть замок «Отпуск»"); tap("Закрепить долю «Ремонт»")
        tap("Прибавить долю «Подарки»"); tap("Прибавить долю «Подарки»"); tap("Убавить долю «Подарки»")
        assertEquals(listOf(49, 31, 20), listOf("Отпуск", "Подарки", "Ремонт").map(::shown))
        tap("Сохранить")
        rule.waitUntil(5_000) { percents() == listOf(49, 31, 20) }
        assertEquals("замок запоминается", listOf(false, false, true), plan("Еда").rules.last().rule.passTo.map { it.locked })
        val february = runBlocking { Ledger(repo.snapshot(), d("5.1.2027")) }
        val got = february.engine.plans.drop(1).map { february.engine.view(it, february.period)!!.cycle.received }
        assertEquals("тысяча за декабрь", listOf(490.rub, 310.rub, 200.rub), got)

        tap("Еда"); tap("Перенос остатка")
        assertEquals("с переносом появился ползунок «Себе»", listOf(26, 33, 21, 20), listOf("Себе", "Отпуск", "Подарки", "Ремонт").map(::shown))
        tap("Закрепить долю «Себе»"); tap("Закрепить долю «Отпуск»"); slide("Подарки", 1f)
        waitFor("Сгорит 20 %: остальные доли закреплены, и недостающее никто не получит.".replace("20 %", "20\u00A0%"))
        tap("Сохранить")
        rule.waitUntil(5_000) { percents() == listOf(26, 33, 1, 20) }
        assertTrue(plan("Еда").rules.last().rule.carryOver)
    }

    @Test fun `бюджеты переставляются удержанием, а удержание без движения ничего не открывает`() {
        start()
        runBlocking {
            for (name in listOf("Первый", "Второй", "Третий")) repo.saveBudget(
                Budget(name = name, startDate = d("1.12.2026")), BudgetRule(budgetId = 0, validFrom = TODAY, amount = 100.rub, cycle = Cycle.MONTH),
                setOf(data().categories.first().id), emptySet(), data().billing,
            )
        }
        tap("Бюджеты"); waitFor("Третий")
        rule.onNodeWithText("Первый").performScrollTo()
        holdAndDrag("Третий", by = -900f)
        rule.waitUntil(5_000) { data().engine.plans.map { it.budget.name } == listOf("Третий", "Первый", "Второй") }
        holdAndDrag("Первый", by = 0f)
        assertEquals("редактор не открылся", 0, rule.onAllNodes(hasText("Сохранить")).fetchSemanticsNodes().size)
        tap("Меню"); tap("Бюджеты", last = true); waitFor("Ежемесячно")
        holdAndDrag("Третий", by = 260f)
        rule.waitUntil(5_000) { data().engine.plans.map { it.budget.name }.indexOf("Третий") > 0 }
        tap("Второй"); waitFor("Сохранить")
    }

    @Test fun `курсор в сумме ставится пальцем`() {
        start()
        tap("Добавить операцию"); tap("Продукты"); type("1200")
        // Сами цифры, без полей вокруг: вместе с ними это одна кнопка.
        fun sum(text: String) = rule.onNode(hasText(text.replace(' ', '\u00A0')), useUnmergedTree = true)
        waitFor("1 200 ₽".replace(' ', '\u00A0'))
        // Ведём палец по сумме влево до упора: курсор встаёт перед первой цифрой.
        sum("1 200 ₽").performTouchInput { swipe(centerRight, Offset(0f, center.y), 300) }
        rule.waitForIdle(); shot("cursor")
        type("5")
        sum("51 200 ₽").performTouchInput { click(centerRight) }
        tap("Стереть, долгое нажатие стирает всё"); tap("Плюс"); type("30")
        waitFor("5 150 ₽".replace(' ', '\u00A0')); shot("cursor-expression")
        // Нажатие на пустое место слева продолжает ввод, а не перескакивает в начало.
        rule.onNode(hasText("5 120".replace(' ', '\u00A0'), substring = true), useUnmergedTree = true).performTouchInput { click(centerLeft) }
        type("5")
        waitFor("5 425 ₽".replace(' ', '\u00A0'))
    }

    @Test fun `дни раскрыты, свёрнутый снова раскрывается при возвращении на вкладку`() {
        start()
        val account = data().accounts.first().id
        runBlocking {
            for ((date, note) in listOf(d("24.12.2026") to "Сегодняшнее", d("20.12.2026") to "Давнее")) repo.save(
                OperationDraft(type = OpType.EXPENSE, date = date, amount = 10.rub, accountId = account, categoryId = data().categories.first().id, note = note),
            )
        }
        tap("Дни"); waitFor("Сегодняшнее"); waitFor("Давнее"); shot("days-open")
        tap("20 декабря"); gone("Давнее")
        // Вкладка запоминается через базу: нажать следующую раньше, чем откроется эта, значит её не открыть.
        tap("Категории"); waitFor("100 %".replace(' ', '\u00A0')); tap("Дни"); waitFor("Давнее")
    }

    @Test fun `в карточке счёта переводы стоят по направлению`() {
        start()
        val (cash, card) = data().accounts.map { it.id }
        runBlocking {
            repo.save(OperationDraft(type = OpType.TRANSFER, date = TODAY, amount = 700.rub, accountId = cash, toAccountId = card))
            repo.save(OperationDraft(type = OpType.EXPENSE, date = TODAY, amount = 100.rub, accountId = card, categoryId = data().categories.first().id))
        }
        fun nbsp(text: String) = text.replace(' ', '\u00A0')
        tap("Счета"); tap("Дебетовая карта")
        waitFor("Продукты"); assertEquals(0, rule.onAllNodes(hasText("Переводы")).fetchSemanticsNodes().size)
        tap("Доходы"); waitFor("Переводы"); waitFor(nbsp("700 ₽"))
        tap("Всё"); waitFor("Пришло"); waitFor(nbsp("+600 ₽"))
        tap("По дням"); waitFor("24 декабря"); waitFor(nbsp("+700 ₽")); waitFor(nbsp("−100 ₽")); shot("account-all-days")
        tap("Назад"); tap("Наличные")
        tap("Расходы"); waitFor("Наличные → Дебетовая карта"); waitFor(nbsp("−700 ₽"))
    }
}
