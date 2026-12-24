package app.exchequer.domain

import app.exchequer.data.AccountType
import app.exchequer.data.CategoryKind
import app.exchequer.data.OpType
import app.exchequer.data.Operation
import org.junit.Assert.assertEquals
import org.junit.Test

class BalancesTest {
    private val cash = account(CASH, AccountType.CASH, 10_000.rub)
    private val card = account(CARD, AccountType.DEBIT, 40_000.rub)
    private val savings = account(SAVINGS, AccountType.CUSTOM, 100_000.rub)
    private val credit = account(CREDIT, AccountType.CREDIT_CARD, 40_000.rub) { copy(creditLimit = 300_000.rub) }

    @Test fun `общий баланс из спецификации 150 000, долг отдельно`() {
        val total = totals(Balances.of(listOf(cash, card, savings, credit), emptyList()).all().values).single()
        assertEquals(150_000.rub, total.balance)
        assertEquals(40_000.rub, total.liabilities)
        assertEquals(110_000.rub, total.net)
    }

    @Test fun `доступно по кредитке 260 000, проценты лимит не уменьшают`() {
        val state = Balances.of(listOf(credit.copy(initialInterest = 20_000.rub)), emptyList()).state(CREDIT)!!
        assertEquals(260_000.rub, state.available)
        assertEquals(60_000.rub, state.owed)
    }

    @Test fun `покупка по кредитке увеличивает долг и не трогает общий баланс`() {
        val states = Balances.of(listOf(card, credit), listOf(expense("1.12.2026", 5_000, account = CREDIT))).all()
        assertEquals(45_000.rub, states.getValue(CREDIT).debt)
        assertEquals(40_000.rub, totals(states.values).single().balance)
    }

    @Test fun `платёж 20 000 сначала гасит проценты`() {
        val account = credit.copy(initialInterest = 2_000.rub)
        val before = Balances.of(listOf(account), emptyList()).state(CREDIT)!!
        val interest = interestShare(20_000.rub, before, interestFirst = true)
        assertEquals(2_000.rub, interest)
        val states = Balances.of(listOf(card, account), listOf(move("1.12.2026", 20_000, CARD, CREDIT, OpType.REPAYMENT, interest))).all()
        assertEquals(22_000.rub, states.getValue(CREDIT).debt)
        assertEquals(0L, states.getValue(CREDIT).interest)
        assertEquals(20_000.rub, states.getValue(CARD).balance)
    }

    @Test fun `платёж только в долг, излишек уходит в проценты`() {
        val state = Balances.of(listOf(credit.copy(initialInterest = 2_000.rub)), emptyList()).state(CREDIT)!!
        assertEquals(0L, interestShare(20_000.rub, state, interestFirst = false))
        assertEquals(1_500.rub, interestShare(41_500.rub, state, interestFirst = false))
        assertEquals(2_000.rub, interestShare(50_000.rub, state, interestFirst = false))
    }

    @Test fun `переплата по кредитке попадает в активы, а не в минус обязательств`() {
        val states = Balances.of(listOf(card, credit), listOf(move("1.12.2026", 45_000, CARD, CREDIT, OpType.REPAYMENT))).all()
        assertEquals(5_000.rub, states.getValue(CREDIT).overpaid)
        assertEquals(5_000.rub, states.getValue(CREDIT).shown)
        val total = totals(states.values).single()
        assertEquals(0L, total.liabilities)
        assertEquals("карта в минусе на 5 000, кредитка в плюсе на 5 000", 0L, total.assets)
        assertEquals((-5_000).rub, total.balance)
    }

    @Test fun `выдача кредита на счёт увеличивает и долг, и баланс`() {
        val loan = account(LOAN, AccountType.LOAN)
        val states = Balances.of(listOf(card, loan), listOf(move("1.12.2026", 100_000, LOAN, CARD))).all()
        assertEquals(100_000.rub, states.getValue(LOAN).debt)
        assertEquals(140_000.rub, states.getValue(CARD).balance)
    }

    @Test fun `тумблеры своего счёта`() {
        val deposit = savings.copy(inTotalBalance = false)
        val hidden = savings.copy(id = 9, inTotalBalance = false, inAssets = false)
        val total = totals(Balances.of(listOf(cash, deposit, hidden), emptyList()).all().values).single()
        assertEquals(10_000.rub, total.balance)
        assertEquals(110_000.rub, total.assets)
    }

    @Test fun `корректировка меняет баланс, но не расходы`() {
        val fix = Operation(type = OpType.ADJUSTMENT, date = d("1.12.2026"), amount = -300.rub, accountId = CARD)
        assertEquals(39_700.rub, Balances.of(listOf(card), listOf(fix)).state(CARD)!!.balance)
        assertEquals(emptyList<CategorySum>(), byCategory(listOf(fix), CategoryKind.EXPENSE))
    }

    @Test fun `валюты не смешиваются, при переводе зачисляется своя сумма`() {
        val dollars = account(DOLLARS, AccountType.DEBIT, 100.rub) { copy(currency = "USD") }
        val states = Balances.of(listOf(card, dollars), listOf(move("1.12.2026", 9_000, CARD, DOLLARS, credited = 100.rub))).all()
        val byCurrency = totals(states.values).associateBy { it.currency }
        assertEquals(31_000.rub, byCurrency.getValue("RUB").balance)
        assertEquals(200.rub, byCurrency.getValue("USD").balance)
    }

    @Test fun `баланс на дату и архивный счёт`() {
        val operations = listOf(expense("1.12.2026", 100), expense("5.12.2026", 200))
        assertEquals(39_900.rub, Balances.of(listOf(card), operations, d("4.12.2026")).state(CARD)!!.balance)
        assertEquals(emptyList<Totals>(), totals(Balances.of(listOf(card.copy(archived = true)), operations).all().values))
    }

    @Test fun `погашение не входит в расходы, проценты входят`() {
        val operations = listOf(
            expense("1.12.2026", 5_000, account = CREDIT),
            move("2.12.2026", 5_000, CARD, CREDIT, OpType.REPAYMENT),
            Operation(id = 900, type = OpType.INTEREST, date = d("3.12.2026"), amount = 500.rub, accountId = CREDIT, categoryId = CAFE),
        )
        val sums = byCategory(operations, CategoryKind.EXPENSE)
        assertEquals(listOf(FOOD to 5_000.rub, CAFE to 500.rub), sums.map { it.categoryId to it.sum })
        assertEquals(5_000.rub, repaid(operations) { it == CARD })
        assertEquals(5_500.rub, byDay(operations).values.sumOf { it.spent })
    }
}
