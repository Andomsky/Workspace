package app.exchequer.ui.accounts

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import app.exchequer.data.AccountType
import app.exchequer.data.ChartSpan
import app.exchequer.data.Keys
import app.exchequer.data.Ledger
import app.exchequer.data.OpType
import app.exchequer.domain.Balances
import app.exchequer.domain.DateRange
import app.exchequer.ui.Dates
import app.exchequer.ui.Ui
import app.exchequer.ui.actions
import app.exchequer.ui.ledger
import app.exchequer.ui.parts.Badge
import app.exchequer.ui.parts.ChoiceRow
import app.exchequer.ui.parts.Divider
import app.exchequer.ui.parts.Empty
import app.exchequer.ui.parts.LineSeries
import app.exchequer.ui.parts.Lines
import app.exchequer.ui.parts.MainButton
import app.exchequer.ui.parts.Panel
import app.exchequer.ui.parts.SectionTitle
import app.exchequer.ui.parts.Sheet

/** Линии графика счетов. Порядок совпадает с цветами [app.exchequer.ui.Palette.lines]. */
enum class AccountLine(val title: String) {
    SPENT("Расходы"),
    EARNED("Доходы"),
    LOANS("Долг по кредитам"),
    CARDS("Долг по кредитным картам"),
    REPAID("Погашение долгов"),
    INTEREST("Проценты по долгам"),
}

class AccountHistory(val points: List<String>, val axis: List<String>, val values: Map<AccountLine, List<Long>>)

/** Значения линий: за день или период суммы, а долги: сколько было на конец дня или периода. */
fun Ledger.accountHistory(span: ChartSpan, currency: String, skipped: Set<Long>): AccountHistory {
    val steps: List<DateRange> = when (span) {
        ChartSpan.PERIOD -> period.dates().takeWhile { it <= today }.map { DateRange(it, it) }.toList()
        ChartSpan.HALF_YEAR -> (-5..0).map { billing.shifted(today, it) }
        ChartSpan.YEAR -> (-11..0).map { billing.shifted(today, it) }
    }.let { all ->
        // Периоды до начала учёта пустые, рисовать их незачем. Но хотя бы три точки оставляем.
        val start = operations.firstOrNull()?.date ?: today
        if (span == ChartSpan.PERIOD) all else all.drop(all.count { it.end < start }.coerceAtMost(all.size - 3))
    }
    val ids = accounts.filter { it.currency == currency && it.id !in skipped }.map { it.id }.toSet()
    val debts = accounts.filter { it.id in ids && !it.archived && it.type.isLiability }
    val balances = Balances(accounts)
    val values = AccountLine.entries.associateWith { mutableListOf<Long>() }
    var next = 0
    for (step in steps) {
        while (next < operations.size && operations[next].date <= step.end) balances.apply(operations[next++])
        val own = operations.subList(0, next).asReversed().takeWhile { it.date >= step.start }.filter { it.accountId in ids || it.toAccountId in ids }
        fun sum(vararg types: OpType) = own.filter { it.type in types && it.accountId in ids }.sumOf { it.amount }
        fun debt(type: AccountType) = debts.filter { it.type == type }.sumOf { balances.state(it.id)?.owed ?: 0 }
        values.getValue(AccountLine.SPENT) += sum(OpType.EXPENSE, OpType.INTEREST)
        values.getValue(AccountLine.EARNED) += sum(OpType.INCOME)
        values.getValue(AccountLine.LOANS) += debt(AccountType.LOAN)
        values.getValue(AccountLine.CARDS) += debt(AccountType.CREDIT_CARD)
        values.getValue(AccountLine.REPAID) += own.filter { it.type == OpType.REPAYMENT && isOwn(it.accountId) }.sumOf { if (it.toAccountId in ids) it.credited else it.amount }
        values.getValue(AccountLine.INTEREST) += sum(OpType.INTEREST)
    }
    val daily = span == ChartSpan.PERIOD
    val every = if (steps.size > 14) 7 else if (steps.size > 7) 3 else 1
    return AccountHistory(
        points = steps.map { if (daily) Dates.day(it.start, today) else Dates.rangeFull(it) },
        axis = steps.mapIndexed { i, it ->
            when {
                !daily -> if (steps.size > 6 && i % 2 == 1) "" else Dates.monthShort(it.start)
                (steps.lastIndex - i) % every == 0 -> it.start.dayOfMonth.toString()
                else -> ""
            }
        },
        values = values,
    )
}

@Composable
fun AccountsChart() {
    val data = ledger
    val prefs = data.prefs
    val history = remember(data, prefs) { data.accountHistory(prefs.chartSpan, data.currency, prefs.chartAccountsOff) }
    val colors = Ui.colors.lines
    // Пустые долговые линии только мешают: их видно, когда долги появятся.
    val lines = AccountLine.entries.filter { line ->
        line.name !in prefs.linesOff && (line == AccountLine.SPENT || line == AccountLine.EARNED || history.values.getValue(line).any { it != 0L })
    }.map { LineSeries(it.title, colors[it.ordinal], history.values.getValue(it)) }
    if (lines.isEmpty()) Empty("Все линии выключены", "Включите нужные в настройках графика.")
    else Lines(lines, history.points, history.axis, data.currency)
}

@Composable
fun ChartSetupSheet(onClose: () -> Unit) {
    val data = ledger
    val actions = actions
    val off = data.prefs.linesOff
    val accountsOff = data.prefs.chartAccountsOff
    Sheet("Настройки графика", onClose) {
        Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState())) {
            SectionTitle("Линии")
            Panel {
                AccountLine.entries.forEachIndexed { i, line ->
                    if (i > 0) Divider()
                    ChoiceRow(line.title, null, line.name !in off) {
                        actions.set(Keys.LINES_OFF, (if (line.name in off) off - line.name else off + line.name).joinToString(";"))
                    }
                }
            }
            SectionTitle("Счета")
            Panel {
                data.liveAccounts.forEachIndexed { i, account ->
                    if (i > 0) Divider()
                    ChoiceRow(account.name, null, account.id !in accountsOff, { Badge(account.icon, account.color, 34.dp) }) {
                        actions.set(Keys.CHART_ACCOUNTS_OFF, (if (account.id in accountsOff) accountsOff - account.id else accountsOff + account.id).joinToString(";"))
                    }
                }
            }
        }
        MainButton("Готово", onClose, Modifier.padding(top = 12.dp))
    }
}
