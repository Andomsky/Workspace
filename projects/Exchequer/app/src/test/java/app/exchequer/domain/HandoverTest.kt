package app.exchequer.domain

import app.exchequer.data.Cycle
import app.exchequer.data.Share
import org.junit.Assert.assertEquals
import org.junit.Test

private const val EAT = 1L
private const val TRIP = 2L
private const val DREAM = 3L
private const val HOME = 4L

/** Передача остатков между бюджетами и отдельные тумблеры остатка и перерасхода. */
class HandoverTest {
    private fun BudgetEngine.limit(id: Long, date: String) = at(id, date)!!.cycle.limit

    /** «Еда» на 10 000 ₽ в месяц отдаёт остаток «Отпуску», который живёт только на остатках и копит их. */
    private fun foodToTrip(today: String, debt: Boolean = false) = BudgetsSetup(today)
        .budget(EAT, 10_000, Cycle.MONTH, FOOD, from = "1.1.2026", debt = debt, passTo = TRIP)
        .budget(TRIP, 0, Cycle.MONTH, CLOTHES, from = "1.1.2026", carry = true, onlyReceived = true)

    @Test fun `остаток приходит получателю в следующем периоде и копится`() {
        val engine = foodToTrip("10.3.2026").engine(expense("15.1.2026", 8_000), expense("15.2.2026", 9_500), expense("5.3.2026", 700, CLOTHES))
        assertEquals("в январе передавать ещё нечего", 0, engine.limit(TRIP, "10.1.2026"))
        assertEquals(2_000.rub, engine.limit(TRIP, "10.2.2026"))
        val march = engine.at(TRIP, "10.3.2026")!!
        assertEquals(2_500.rub, march.cycle.limit)
        assertEquals(1_800.rub, march.cycle.left)
        assertEquals("за март пришли 500 из февраля", 500.rub, march.received)
        assertEquals("переданное у себя не остаётся", 10_000.rub, engine.limit(EAT, "10.3.2026"))
        assertEquals(2_000.rub, engine.at(EAT, "10.1.2026")!!.passed)
        assertEquals("март ещё идёт", 0, engine.at(EAT, "10.3.2026")!!.passed)
    }

    @Test fun `перерасход получателя не трогает, а из своего бюджета вычитается только с тумблером`() {
        val spent = expense("15.1.2026", 12_000)
        val without = foodToTrip("10.2.2026").engine(spent)
        assertEquals(0, without.limit(TRIP, "10.2.2026"))
        assertEquals(10_000.rub, without.limit(EAT, "10.2.2026"))
        assertEquals(8_000.rub, foodToTrip("10.2.2026", debt = true).engine(spent).limit(EAT, "10.2.2026"))
    }

    @Test fun `остаток и перерасход переносятся независимо`() {
        fun february(carry: Boolean, debt: Boolean, spent: Int) = BudgetsSetup("10.2.2026")
            .budget(EAT, 10_000, Cycle.MONTH, FOOD, from = "1.1.2026", carry = carry, debt = debt)
            .engine(expense("15.1.2026", spent)).limit(EAT, "10.2.2026")
        assertEquals(listOf(12_000.rub, 10_000.rub), listOf(8_000, 12_000).map { february(carry = true, debt = false, spent = it) })
        assertEquals(listOf(10_000.rub, 8_000.rub), listOf(8_000, 12_000).map { february(carry = false, debt = true, spent = it) })
    }

    @Test fun `дневной бюджет отдаёт остаток каждый день, сегодняшний ещё нет`() {
        val engine = BudgetsSetup("4.12.2026")
            .budget(EAT, 1_000, Cycle.DAY, FOOD, from = "1.12.2026", passTo = TRIP)
            .budget(TRIP, 500, Cycle.MONTH, CLOTHES, from = "1.12.2026")
            .engine(expense("1.12.2026", 400), expense("2.12.2026", 1_700), expense("3.12.2026", 900), expense("4.12.2026", 10))
        val trip = engine.at(TRIP, "4.12.2026")!!
        assertEquals("600 за первое, 0 за второе, 100 за третье", 700.rub, trip.cycle.received)
        assertEquals("свой лимит и полученное складываются", 1_200.rub, trip.periodLimit)
        assertEquals(700.rub, engine.at(EAT, "4.12.2026")!!.passed)
    }

    @Test fun `цепочка из трёх бюджетов`() {
        val engine = BudgetsSetup("10.3.2026")
            .budget(EAT, 10_000, Cycle.MONTH, FOOD, from = "1.1.2026", passTo = TRIP)
            .budget(TRIP, 5_000, Cycle.MONTH, CAFE, from = "1.1.2026", passTo = DREAM)
            .budget(DREAM, 0, Cycle.MONTH, CLOTHES, from = "1.1.2026", onlyReceived = true)
            .engine(expense("5.1.2026", 9_000), expense("5.1.2026", 5_000, CAFE), expense("5.2.2026", 10_000), expense("5.2.2026", 2_000, CAFE))
        assertEquals("февраль: 5 000 своих и 1 000 от «Еды»", 6_000.rub, engine.limit(TRIP, "10.2.2026"))
        assertEquals("март: остаток второго вместе с полученным", 4_000.rub, engine.limit(DREAM, "10.3.2026"))
    }

    @Test fun `круг в старых условиях не зацикливает расчёт`() {
        val engine = BudgetsSetup("10.4.2026")
            .budget(EAT, 1_000, Cycle.MONTH, FOOD, from = "1.1.2026", passTo = TRIP)
            .budget(TRIP, 1_000, Cycle.MONTH, CAFE, from = "1.1.2026", passTo = EAT)
            .engine()
        assertEquals("в феврале каждый получил по тысяче, в марте по две", 4_000.rub, engine.limit(EAT, "10.4.2026"))
    }

    @Test fun `получатель, который ещё не начался, дождётся своих денег`() {
        val engine = BudgetsSetup("10.3.2026")
            .budget(EAT, 10_000, Cycle.MONTH, FOOD, from = "1.1.2026", passTo = TRIP)
            .budget(TRIP, 100, Cycle.MONTH, CLOTHES, from = "5.3.2026")
            .engine(expense("5.1.2026", 9_000), expense("5.2.2026", 9_800))
        assertEquals("100 своих, 1 000 за январь и 200 за февраль", 1_300.rub, engine.at(TRIP, "10.3.2026")!!.periodLimit)
    }

    @Test fun `удалённый бюджет больше не передаёт, но прежние передачи остаются`() {
        val engine = BudgetsSetup("10.4.2026")
            .budget(EAT, 10_000, Cycle.MONTH, FOOD, from = "1.1.2026", passTo = TRIP, archived = "20.3.2026")
            .budget(TRIP, 0, Cycle.MONTH, CLOTHES, from = "1.1.2026", carry = true, onlyReceived = true)
            .engine(expense("5.1.2026", 9_000), expense("5.2.2026", 9_800))
        assertEquals(1_200.rub, engine.limit(TRIP, "10.4.2026"))
    }

    @Test fun `последний остаток закончившегося бюджета тоже уходит`() {
        val engine = BudgetsSetup("20.1.2026")
            .budget(EAT, 10_000, Cycle.MONTH, FOOD, from = "1.1.2026", until = "15.1.2026", passTo = TRIP)
            .budget(TRIP, 0, Cycle.MONTH, CLOTHES, from = "1.1.2026", onlyReceived = true)
            .engine(expense("5.1.2026", 9_000), expense("16.1.2026", 500))
        assertEquals(1_000.rub, engine.limit(TRIP, "20.1.2026"))
    }

    @Test fun `виток, оборванный сменой периода, остаток не передаёт`() {
        val engine = BudgetsSetup("25.1.2026")
            .budget(EAT, 30_000, Cycle.MONTH, FOOD, from = "1.1.2026", passTo = TRIP)
            .rule(EAT, "12.1.2026", 7_000, Cycle.WEEK, FOOD, passTo = TRIP)
            .budget(TRIP, 0, Cycle.MONTH, CLOTHES, from = "1.1.2026", onlyReceived = true)
            .engine(expense("13.1.2026", 6_000))
        assertEquals("только неделя с 12 по 18 января", 1_000.rub, engine.limit(TRIP, "25.1.2026"))
    }

    @Test fun `выключенный бюджет не передаёт и не копит`() {
        val engine = BudgetsSetup("10.4.2026")
            .budget(EAT, 10_000, Cycle.MONTH, FOOD, from = "1.1.2026", passTo = TRIP)
            .rule(EAT, "1.2.2026", 10_000, Cycle.MONTH, FOOD, passTo = TRIP, active = false)
            .rule(EAT, "1.4.2026", 10_000, Cycle.MONTH, FOOD, passTo = TRIP)
            .budget(TRIP, 0, Cycle.MONTH, CLOTHES, from = "1.1.2026", carry = true, onlyReceived = true)
            .engine(expense("5.1.2026", 9_000))
        assertEquals(1_000.rub, engine.limit(TRIP, "10.4.2026"))
    }

    @Test fun `годовой получатель делит полученное на оставшиеся периоды`() {
        val engine = BudgetsSetup("10.7.2026")
            .budget(EAT, 10_000, Cycle.MONTH, FOOD, from = "1.6.2026", passTo = TRIP)
            .budget(TRIP, 0, Cycle.YEAR, CLOTHES, from = "1.1.2026", onlyReceived = true)
            .engine(expense("5.6.2026", 4_000))
        assertEquals(1_000.rub, engine.at(TRIP, "10.7.2026")!!.periodLimit)
        assertEquals("в июне денег ещё не было", 0, engine.at(TRIP, "10.6.2026")!!.periodLimit)
    }

    @Test fun `недельный получатель без переноса тратит полученное всю неделю`() {
        // 1 января 2027 года: пятница. Декабрьский остаток приходит посреди недели 28.12–3.01.
        val engine = BudgetsSetup("2.1.2027")
            .budget(EAT, 10_000, Cycle.MONTH, FOOD, from = "1.12.2026", passTo = TRIP)
            .budget(TRIP, 700, Cycle.WEEK, CLOTHES, from = "28.12.2026")
            .engine(expense("5.12.2026", 9_000))
        val view = engine.at(TRIP, "2.1.2027")!!
        assertEquals(1_700.rub, view.cycle.limit)
        assertEquals("31 день по 100 и полученная тысяча", 4_100.rub, view.periodLimit)
    }

    @Test fun `в средний бюджет чужие остатки не входят`() {
        val average = foodToTrip("10.3.2026").engine().average(Billing(1).containing(d("10.3.2026")))
        assertEquals(10_000.rub, average.getValue("RUB"))
    }

    @Test fun `получателем нельзя выбрать того, кто сам передаёт этому бюджету`() {
        val engine = BudgetsSetup("10.3.2026")
            .budget(EAT, 1, Cycle.MONTH, FOOD, from = "1.1.2026", passTo = TRIP)
            .budget(TRIP, 1, Cycle.MONTH, CAFE, from = "1.1.2026", passTo = DREAM)
            .budget(DREAM, 1, Cycle.MONTH, BUS, from = "1.1.2026")
            .budget(4, 1, Cycle.MONTH, BUS, from = "1.1.2026", currency = "USD")
            .budget(5, 1, Cycle.MONTH, BUS, from = "1.1.2026", archived = "1.2.2026")
            .engine()
        fun names(id: Long) = engine.receivers(id, "RUB").map { it.budget.id }
        assertEquals(listOf(TRIP, DREAM), names(EAT))
        assertEquals(listOf(DREAM), names(TRIP))
        assertEquals(emptyList<Long>(), names(DREAM))
        assertEquals("новый бюджет может выбрать любой", listOf(EAT, TRIP, DREAM), names(0))
        assertEquals(listOf(EAT), engine.givers(TRIP).map { it.budget.id })
    }

    /** «Еда» отдаёт тысячу с копейками троим. */
    private fun foodToThree(shares: List<Share>, today: String = "10.3.2026", edit: BudgetsSetup.() -> Unit = {
        for (id in listOf(TRIP, DREAM, HOME)) budget(id, 0, Cycle.MONTH, CLOTHES, from = "1.1.2026", carry = true, onlyReceived = true)
    }) = BudgetsSetup(today).budget(EAT, 10_000, Cycle.MONTH, FOOD, from = "1.1.2026", shares = shares).apply(edit)
        .engine(expense("5.1.2026", 9_000), expense("5.2.2026", 9_000))

    private fun BudgetEngine.limits(date: String) = listOf(TRIP, DREAM, HOME).map { id -> at(id, date)?.cycle?.limit ?: 0 }

    @Test fun `остаток делится между несколькими поровну и по процентам`() {
        val evenly = listOf(Share(TRIP), Share(DREAM), Share(HOME))
        assertEquals("1 000 на троих, лишний рубль верхнему", listOf(334.rub, 333.rub, 333.rub), foodToThree(evenly).limits("10.2.2026"))
        assertEquals("за два месяца", listOf(668.rub, 666.rub, 666.rub), foodToThree(evenly).limits("10.3.2026"))
        assertEquals(1_000.rub, foodToThree(evenly).at(EAT, "10.1.2026")!!.passed)
        val percents = listOf(Share(TRIP, 20), Share(DREAM, 50), Share(HOME, 30))
        assertEquals(listOf(200.rub, 500.rub, 300.rub), foodToThree(percents).limits("10.2.2026"))
    }

    @Test fun `доля удалённого получателя достаётся остальным, прежние передачи не меняются`() {
        val shares = listOf(Share(TRIP, 20), Share(DREAM, 50), Share(HOME, 30))
        val engine = foodToThree(shares) {
            budget(TRIP, 0, Cycle.MONTH, CLOTHES, from = "1.1.2026", carry = true, onlyReceived = true)
            budget(DREAM, 0, Cycle.MONTH, CLOTHES, from = "1.1.2026", carry = true, onlyReceived = true, archived = "20.2.2026")
            budget(HOME, 0, Cycle.MONTH, CLOTHES, from = "1.1.2026", carry = true, onlyReceived = true)
        }
        assertEquals("в марте тысяча делится как 20 к 30", listOf(600.rub, 0, 900.rub), engine.limits("10.3.2026"))
        assertEquals("в феврале удалённый ещё получал", listOf(200.rub, 0, 300.rub), engine.limits("10.2.2026"))
        assertEquals(listOf(TRIP, HOME), engine.heirs(engine.plan(EAT).budget, engine.plan(EAT).rules.last().rule).map { it.budgetId })
        assertEquals(1_000.rub, engine.at(EAT, "10.2.2026")!!.passed)
    }

    @Test fun `если получать некому, остаток никуда не уходит`() {
        val engine = BudgetsSetup("10.3.2026")
            .budget(EAT, 10_000, Cycle.MONTH, FOOD, from = "1.1.2026", passTo = TRIP)
            .budget(TRIP, 0, Cycle.MONTH, CLOTHES, from = "1.1.2026", until = "15.1.2026", onlyReceived = true)
            .engine(expense("5.1.2026", 9_000))
        assertEquals("получатель закончился в январе", 0, engine.at(EAT, "10.1.2026")!!.passed)
        val foreign = BudgetsSetup("10.3.2026")
            .budget(EAT, 10_000, Cycle.MONTH, FOOD, from = "1.1.2026", passTo = TRIP)
            .budget(TRIP, 5, Cycle.MONTH, CLOTHES, from = "1.1.2026", currency = "USD")
            .engine(expense("5.1.2026", 9_000))
        assertEquals("рубли в долларовый бюджет не попадают", 5.rub, foreign.limit(TRIP, "10.2.2026"))
    }

    @Test fun `круг виден и через нескольких получателей`() {
        val engine = BudgetsSetup("10.3.2026")
            .budget(EAT, 1, Cycle.MONTH, FOOD, from = "1.1.2026", shares = listOf(Share(TRIP), Share(DREAM)))
            .budget(TRIP, 1, Cycle.MONTH, CAFE, from = "1.1.2026")
            .budget(DREAM, 1, Cycle.MONTH, BUS, from = "1.1.2026", passTo = HOME)
            .budget(HOME, 1, Cycle.MONTH, BUS, from = "1.1.2026")
            .engine()
        assertEquals("«Еда» передаёт ему через третий бюджет", listOf(TRIP), engine.receivers(HOME, "RUB").map { it.budget.id })
        assertEquals(listOf(EAT), engine.givers(DREAM).map { it.budget.id })
    }

    /** «Еда» с переносом и передачей сразу: часть остатка остаётся ей самой. */
    private fun foodKeeps(shares: List<Share>, carry: Boolean = true) = BudgetsSetup("10.3.2026")
        .budget(EAT, 10_000, Cycle.MONTH, FOOD, from = "1.1.2026", carry = carry, debt = false, shares = shares)
        .budget(TRIP, 0, Cycle.MONTH, CLOTHES, from = "1.1.2026", carry = true, onlyReceived = true)
        .engine(expense("5.1.2026", 9_000), expense("5.2.2026", 9_000))

    @Test fun `с переносом часть остатка остаётся в самом бюджете`() {
        val engine = foodKeeps(listOf(Share(Share.SELF, 40), Share(TRIP, 60)))
        assertEquals("в январе осталась тысяча: 400 себе, 600 «Отпуску»", listOf(10_400.rub, 600.rub), listOf(EAT, TRIP).map { engine.limit(it, "10.2.2026") })
        assertEquals("в феврале остаток уже 1 400: 560 себе и 840 туда", listOf(10_560.rub, 1_440.rub), listOf(EAT, TRIP).map { engine.limit(it, "10.3.2026") })
        assertEquals("передано только то, что ушло другим", 600.rub, engine.at(EAT, "10.1.2026")!!.passed)
        val evenly = foodKeeps(listOf(Share(Share.SELF), Share(TRIP)))
        assertEquals(listOf(10_500.rub, 500.rub), listOf(EAT, TRIP).map { evenly.limit(it, "10.2.2026") })
    }

    @Test fun `недостающее до ста процентов сгорает`() {
        val engine = BudgetsSetup("10.2.2026")
            .budget(EAT, 10_000, Cycle.MONTH, FOOD, from = "1.1.2026", shares = listOf(Share(TRIP, 50, locked = true), Share(DREAM, 20)))
            .budget(TRIP, 0, Cycle.MONTH, CLOTHES, from = "1.1.2026", onlyReceived = true)
            .budget(DREAM, 0, Cycle.MONTH, CLOTHES, from = "1.1.2026", onlyReceived = true)
            .engine(expense("5.1.2026", 9_000))
        assertEquals("500 и 200, а 300 не достались никому", listOf(500.rub, 200.rub), listOf(TRIP, DREAM).map { engine.limit(it, "10.2.2026") })
        assertEquals("и себе не остались", 10_000.rub, engine.limit(EAT, "10.2.2026"))
        assertEquals(700.rub, engine.at(EAT, "10.1.2026")!!.passed)
    }

    @Test fun `выключенный перенос долю себе не оставляет`() {
        val engine = foodKeeps(listOf(Share(TRIP)), carry = false)
        assertEquals(listOf(10_000.rub, 1_000.rub), listOf(EAT, TRIP).map { engine.limit(it, "10.2.2026") })
    }

    @Test fun `тумблер переноса добавляет и убирает долю себе`() {
        val rule = foodKeeps(listOf(Share(TRIP)), carry = false).plan(EAT).rules.last().rule
        assertEquals("один получатель без переноса забирает всё", listOf(Share(TRIP)), rule.sharedWith().passTo)
        val both = rule.copy(carryOver = true).sharedWith()
        assertEquals("с переносом делится поровну с самим бюджетом", listOf(Share(Share.SELF), Share(TRIP)), both.passTo)
        assertEquals(listOf(Share(TRIP)), both.copy(carryOver = false).sharedWith().passTo)
        assertEquals("новые получатели встают после «Себе»", listOf(Share.SELF, TRIP, DREAM), both.sharedWith(listOf(TRIP, DREAM)).passTo.map { it.budgetId })
        assertEquals("перенос без передачи никого не делит", emptyList<Share>(), rule.copy(carryOver = true, passTo = emptyList()).sharedWith().passTo)
    }
}
