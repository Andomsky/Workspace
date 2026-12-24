package app.exchequer.ui

import android.app.Application
import androidx.activity.ComponentActivity
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onLast
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.unit.dp
import androidx.room.Room
import androidx.test.core.app.ApplicationProvider
import app.exchequer.data.AppDatabase
import app.exchequer.data.CategoryKind
import app.exchequer.data.Ledger
import app.exchequer.data.OpType
import app.exchequer.data.Repository
import app.exchequer.domain.rub
import com.github.takahirom.roborazzi.ExperimentalRoborazziApi
import com.github.takahirom.roborazzi.captureScreenRoboImage
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.cancel
import kotlinx.coroutines.runBlocking
import org.junit.After
import org.junit.Assert.assertEquals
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
}
