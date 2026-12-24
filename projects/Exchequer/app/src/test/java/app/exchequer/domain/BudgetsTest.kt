package app.exchequer.domain

import app.exchequer.data.CategoryKind
import app.exchequer.data.Cycle
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Test

class BudgetsTest {
    @Test fun `перенос копится, в марте доступно 26 000`() {
        val engine = BudgetsSetup("10.3.2026")
            .budget(1, 10_000, Cycle.MONTH, FOOD, from = "1.1.2026", carry = true)
            .engine(expense("15.1.2026", 4_000))
        assertEquals(26_000.rub, engine.at(1, "10.3.2026")!!.periodLimit)
    }

    @Test fun `перерасход вычитается, пока не погасится`() {
        val engine = BudgetsSetup("10.3.2026")
            .budget(1, 10_000, Cycle.MONTH, FOOD, from = "1.1.2026", carry = true)
            .engine(expense("15.1.2026", 25_000))
        assertEquals(-5_000.rub, engine.at(1, "10.2.2026")!!.periodLimit)
        assertEquals(5_000.rub, engine.at(1, "10.3.2026")!!.periodLimit)
    }

    @Test fun `без переноса остаток сгорает`() {
        val engine = BudgetsSetup("10.3.2026")
            .budget(1, 10_000, Cycle.MONTH, FOOD, from = "1.1.2026")
            .engine(expense("15.1.2026", 4_000))
        assertEquals(10_000.rub, engine.at(1, "10.3.2026")!!.periodLimit)
    }

    @Test fun `новый лимит не меняет прошлые периоды`() {
        val engine = BudgetsSetup("10.3.2026")
            .budget(1, 30_000, Cycle.MONTH, FOOD, from = "1.1.2026")
            .rule(1, "1.3.2026", 40_000, Cycle.MONTH, FOOD)
            .engine()
        assertEquals(30_000.rub, engine.at(1, "10.1.2026")!!.periodLimit)
        assertEquals(40_000.rub, engine.at(1, "10.3.2026")!!.periodLimit)
    }

    @Test fun `месячный бюджет обновляется с расчётным периодом, расходы до начала не считаются`() {
        val engine = BudgetsSetup("20.12.2026", startDay = 15)
            .budget(1, 30_000, Cycle.MONTH, FOOD, from = "5.12.2026")
            .engine(expense("4.12.2026", 100), expense("5.12.2026", 200), expense("15.12.2026", 400))
        assertEquals(200.rub, engine.at(1, "10.12.2026", 15)!!.periodSpent)
        val current = engine.at(1, "20.12.2026", 15)!!
        assertEquals(400.rub, current.periodSpent)
        assertEquals(DateRange(d("15.12.2026"), d("14.1.2027")), current.cycle.range)
        assertNull(engine.at(1, "10.11.2026", 15))
    }

    @Test fun `одна категория в трёх бюджетах, расход один`() {
        val purchase = expense("10.12.2026", 1_000)
        val engine = BudgetsSetup("20.12.2026")
            .budget(1, 5_000, Cycle.MONTH, FOOD, from = "1.12.2026")
            .budget(2, 6_000, Cycle.MONTH, FOOD, CAFE, from = "1.12.2026")
            .budget(3, 7_000, Cycle.MONTH, FOOD, BUS, from = "1.12.2026")
            .engine(purchase)
        assertEquals(listOf(1_000.rub, 1_000.rub, 1_000.rub), (1L..3L).map { engine.at(it, "20.12.2026")!!.periodSpent })
        assertEquals(1_000.rub, byCategory(listOf(purchase), CategoryKind.EXPENSE).sumOf { it.sum })
    }

    @Test fun `все невыбранные берут категории без бюджета, лишние можно убрать`() {
        val operations = arrayOf(expense("2.12.2026", 1), expense("2.12.2026", 10, CAFE), expense("2.12.2026", 100, CLOTHES), expense("2.12.2026", 1_000, BUS))
        val engine = BudgetsSetup("20.12.2026")
            .budget(1, 30_000, Cycle.MONTH, FOOD, from = "1.12.2026")
            .budget(2, 20_000, Cycle.MONTH, from = "1.12.2026", rest = true, except = setOf(BUS))
            .engine(*operations)
        val rest = engine.at(2, "20.12.2026")!!
        assertEquals(setOf(CAFE, CLOTHES), rest.categories)
        assertEquals(110.rub, rest.periodSpent)
    }

    @Test fun `выключенный бюджет освобождает свои категории`() {
        val engine = BudgetsSetup("20.12.2026")
            .budget(1, 30_000, Cycle.MONTH, FOOD, from = "1.11.2026")
            .rule(1, "1.12.2026", 30_000, Cycle.MONTH, FOOD, active = false)
            .budget(2, 20_000, Cycle.MONTH, from = "1.11.2026", rest = true)
            .engine()
        assertNull(engine.at(1, "20.12.2026"))
        assertEquals(setOf(FOOD, CAFE, BUS, CLOTHES), engine.at(2, "20.12.2026")!!.categories)
        assertEquals(setOf(CAFE, BUS, CLOTHES), engine.at(2, "20.11.2026")!!.categories)
    }

    @Test fun `дневной бюджет показывает сегодня и весь период`() {
        val engine = BudgetsSetup("24.12.2026")
            .budget(1, 1_000, Cycle.DAY, FOOD, from = "1.12.2026")
            .engine(expense("24.12.2026", 350), expense("3.12.2026", 2_000))
        val view = engine.at(1, "24.12.2026")!!
        assertEquals(350.rub, view.cycle.spent)
        assertEquals(1_000.rub, view.cycle.limit)
        assertEquals(2_350.rub, view.periodSpent)
        assertEquals(31_000.rub, view.periodLimit)
    }

    @Test fun `годовой бюджет делит остаток на оставшиеся периоды`() {
        val engine = BudgetsSetup("10.7.2026")
            .budget(1, 120_000, Cycle.YEAR, FOOD, from = "10.1.2026")
            .engine(expense("10.1.2026", 50_000), expense("30.6.2026", 40_000), expense("5.7.2026", 1_200))
        val view = engine.at(1, "10.7.2026")!!
        assertEquals(5_000.rub, view.periodLimit)
        assertEquals(1_200.rub, view.periodSpent)
        assertEquals(DateRange(d("1.1.2026"), d("31.12.2026")), view.cycle.range.copy(start = d("1.1.2026")))
        assertEquals(91_200.rub, view.cycle.spent)
    }

    @Test fun `недельный бюджет на границе расчётных периодов`() {
        // 1 января 2027 года: пятница. Неделя 28.12–3.01 разрезана границей месяца.
        val engine = BudgetsSetup("15.1.2027")
            .budget(1, 7_000, Cycle.WEEK, FOOD, from = "28.12.2026", carry = true)
            .engine(expense("29.12.2026", 1_000), expense("2.1.2027", 500))
        val view = engine.at(1, "15.1.2027")!!
        // 31 день января по 1 000 ₽ и остаток четырёх декабрьских дней: 4 000 − 1 000.
        assertEquals(34_000.rub, view.periodLimit)
        assertEquals(500.rub, view.periodSpent)
        assertEquals(DateRange(d("11.1.2027"), d("17.1.2027")), view.cycle.range)
        assertEquals((7_000 + 7_000 + 7_000 - 1_500).rub, view.cycle.limit)
    }

    @Test fun `свой период считается от даты начала`() {
        val engine = BudgetsSetup("24.12.2026")
            .budget(1, 1_000, Cycle.CUSTOM, FOOD, from = "5.12.2026", days = 10)
            .engine(expense("24.12.2026", 70), expense("25.12.2026", 1), expense("14.12.2026", 5))
        assertEquals(DateRange(d("15.12.2026"), d("24.12.2026")), engine.at(1, "24.12.2026")!!.cycle.range)
        assertEquals(70.rub, engine.at(1, "24.12.2026")!!.cycle.spent)
    }

    @Test fun `смена периода с месяца на неделю не ломает историю`() {
        val engine = BudgetsSetup("16.12.2026")
            .budget(1, 30_000, Cycle.MONTH, FOOD, from = "1.11.2026", carry = true)
            .rule(1, "14.12.2026", 7_000, Cycle.WEEK, FOOD, carry = true)
            .engine(expense("10.11.2026", 10_000), expense("15.12.2026", 300))
        assertEquals(30_000.rub, engine.at(1, "10.11.2026")!!.periodLimit)
        val now = engine.at(1, "16.12.2026")!!
        assertEquals(DateRange(d("14.12.2026"), d("20.12.2026")), now.cycle.range)
        assertEquals("при смене периода перенос начинается заново", 7_000.rub, now.cycle.limit)
        assertEquals(300.rub, now.cycle.spent)
    }

    @Test fun `средний бюджет складывает все работающие, пересечения не вычитаются`() {
        val period = Billing(1).containing(d("24.12.2026"))
        val engine = BudgetsSetup("24.12.2026")
            .budget(1, 30_000, Cycle.MONTH, FOOD, CAFE, from = "1.12.2026")
            .budget(2, 50_000, Cycle.MONTH, FOOD, BUS, from = "1.12.2026")
            .budget(3, 1_000, Cycle.DAY, CAFE, from = "1.12.2026")
            .budget(4, 120_000, Cycle.YEAR, BUS, from = "1.12.2026")
            .budget(5, 700, Cycle.WEEK, BUS, from = "1.12.2026")
            .budget(6, 999, Cycle.MONTH, BUS, from = "1.1.2027")
            .budget(7, 50, Cycle.MONTH, BUS, from = "1.12.2026", currency = "USD")
            .engine()
        assertEquals((30_000 + 50_000 + 31_000 + 10_000 + 3_100).rub, engine.average(period).getValue("RUB"))
        assertEquals(50.rub, engine.average(period).getValue("USD"))
    }

    @Test fun `бюджет считает траты только в своей валюте`() {
        val engine = BudgetsSetup("24.12.2026")
            .budget(1, 100, Cycle.MONTH, FOOD, from = "1.12.2026", currency = "USD")
            .engine(expense("5.12.2026", 5_000), expense("5.12.2026", 20, account = DOLLARS))
        assertEquals(20.rub, engine.at(1, "24.12.2026")!!.periodSpent)
    }

    @Test fun `после даты окончания бюджет не действует`() {
        val engine = BudgetsSetup("24.12.2026")
            .budget(1, 1_000, Cycle.DAY, FOOD, from = "1.11.2026", until = "10.11.2026")
            .engine(expense("10.11.2026", 10), expense("11.11.2026", 100))
        assertNotNull(engine.at(1, "24.11.2026"))
        assertEquals(10.rub, engine.at(1, "24.11.2026")!!.periodSpent)
        assertEquals(10_000.rub, engine.at(1, "24.11.2026")!!.periodLimit)
        assertNull(engine.at(1, "24.12.2026"))
        assertEquals(emptyMap<String, Long>(), engine.average(Billing(1).containing(d("24.12.2026"))))
    }
}
