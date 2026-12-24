package app.exchequer.domain

import app.exchequer.data.Account
import app.exchequer.data.OpType
import app.exchequer.data.Operation
import java.time.LocalDate

/**
 * Состояние счёта. У своих счетов есть [balance], у кредитки и кредита: [debt] и [interest].
 * Отрицательный долг означает переплату.
 */
data class AccountState(
    val account: Account,
    val balance: Long = 0,
    val debt: Long = 0,
    val interest: Long = 0,
) {
    /** Сколько всего должен: долг вместе с накопленными процентами. */
    val owed: Long get() = maxOf(debt, 0) + maxOf(interest, 0)
    val overpaid: Long get() = maxOf(-debt, 0)

    /** Доступно по кредитке: лимит минус долг. Проценты лимит не уменьшают. */
    val available: Long get() = account.creditLimit - debt

    /** Число для списка счетов: у долга со знаком минус. */
    val shown: Long get() = if (account.type.isLiability) overpaid - owed else balance
}

/** Итоги по одной валюте. Разные валюты не складываются. */
data class Totals(
    val currency: String,
    val balance: Long = 0,
    val assets: Long = 0,
    val liabilities: Long = 0,
) {
    val net: Long get() = assets - liabilities
}

class Balances(accounts: List<Account>) {
    private class Slot(val account: Account) {
        /** Свои счета: баланс. Обязательства: долг. */
        var principal = account.initialBalance
        var interest = account.initialInterest
    }

    private val slots = accounts.associate { it.id to Slot(it) }

    fun apply(op: Operation) {
        val from = slots[op.accountId] ?: return
        val fromIsDebt = from.account.type.isLiability
        when (op.type) {
            OpType.EXPENSE -> from.principal += if (fromIsDebt) op.amount else -op.amount
            OpType.INCOME -> from.principal += if (fromIsDebt) -op.amount else op.amount
            OpType.INTEREST -> from.interest += op.amount
            OpType.ADJUSTMENT -> {
                from.principal += op.amount
                from.interest += op.interestPart
            }
            OpType.TRANSFER, OpType.REPAYMENT -> {
                from.principal += if (fromIsDebt) op.amount else -op.amount
                val to = slots[op.toAccountId] ?: return
                if (to.account.type.isLiability) {
                    to.principal -= op.credited - op.interestPart
                    to.interest -= op.interestPart
                } else {
                    to.principal += op.credited
                }
            }
        }
    }

    fun state(accountId: Long): AccountState? = slots[accountId]?.toState()

    fun all(): Map<Long, AccountState> = slots.mapValues { it.value.toState() }

    private fun Slot.toState() =
        if (account.type.isLiability) AccountState(account, debt = principal, interest = interest)
        else AccountState(account, balance = principal)

    companion object {
        fun of(accounts: List<Account>, operations: List<Operation>, until: LocalDate? = null): Balances =
            Balances(accounts).apply {
                for (op in operations) if (until == null || op.date <= until) apply(op)
            }
    }
}

/** Итоги по валютам в порядке появления счетов. Архивные счета не учитываются. */
fun totals(states: Collection<AccountState>): List<Totals> =
    states.filter { !it.account.archived }
        .groupBy { it.account.currency }
        .map { (currency, group) ->
            var balance = 0L
            var assets = 0L
            var liabilities = 0L
            for (s in group) {
                if (s.account.type.isLiability) {
                    liabilities += s.owed
                    assets += s.overpaid
                } else {
                    if (s.account.inTotalBalance) balance += s.balance
                    if (s.account.inAssets) assets += s.balance
                }
            }
            Totals(currency, balance, assets, liabilities)
        }

/**
 * Какая часть платежа гасит проценты. Если платёж больше остатка долга, излишек идёт в проценты,
 * даже когда выбрано «только долг»: иначе появилась бы переплата при живых процентах.
 */
fun interestShare(payment: Long, state: AccountState, interestFirst: Boolean): Long {
    val interest = maxOf(state.interest, 0)
    return if (interestFirst) minOf(payment, interest)
    else (payment - maxOf(state.debt, 0)).coerceIn(0, interest)
}
