package app.exchequer.ui.accounts

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import app.exchequer.R
import app.exchequer.data.AccountType
import app.exchequer.data.Keys
import app.exchequer.data.OpType
import app.exchequer.domain.AccountState
import app.exchequer.domain.CategorySum
import app.exchequer.domain.Flow
import app.exchequer.domain.NEWEST_FIRST
import app.exchequer.domain.byCategory
import app.exchequer.domain.flow
import app.exchequer.ui.Route
import app.exchequer.ui.Ui
import app.exchequer.ui.actions
import app.exchequer.ui.finance.CategoryBlock
import app.exchequer.ui.finance.DayBlock
import app.exchequer.ui.finance.OperationRow
import app.exchequer.ui.finance.PeriodBar
import app.exchequer.ui.finance.slices
import app.exchequer.ui.finance.toggled
import app.exchequer.ui.ledger
import app.exchequer.ui.money
import app.exchequer.ui.nav
import app.exchequer.ui.parts.AmountSheet
import app.exchequer.ui.parts.BackBar
import app.exchequer.ui.parts.Badge
import app.exchequer.ui.parts.Donut
import app.exchequer.ui.parts.Empty
import app.exchequer.ui.parts.FitText
import app.exchequer.ui.parts.IconAction
import app.exchequer.ui.parts.Page
import app.exchequer.ui.parts.Panel
import app.exchequer.ui.parts.Progress
import app.exchequer.ui.parts.SectionTitle
import app.exchequer.ui.parts.Segments
import app.exchequer.ui.parts.SoftButton
import app.exchequer.ui.parts.Turnover

private enum class CardTab { INCOME, EXPENSE, ALL }

/**
 * Карточка счёта: остаток или долг, быстрые действия и операции за выбранный период.
 * Полученные переводы стоят среди доходов, отправленные среди расходов: здесь важно, что пришло на счёт и что с него ушло.
 */
@Composable
fun AccountScreen(id: Long) {
    val data = ledger
    val nav = nav
    val actions = actions
    val state = data.states[id]
    if (state == null) {
        Page({ BackBar("Счёт", nav::back) }) { Empty("Счёта больше нет", "") }
        return
    }
    val account = state.account
    val byDays = data.prefs.accountByDays
    var shift by rememberSaveable { mutableIntStateOf(0) }
    var tab by rememberSaveable { mutableStateOf(if (account.inExpenses) CardTab.EXPENSE else CardTab.ALL) }
    // Дни всегда раскрыты. Свёрнутые вручную помнятся, пока не сменится вкладка или период.
    var closed by rememberSaveable(tab, byDays, shift) { mutableStateOf(longArrayOf()) }
    val period = data.billing.shifted(data.today, shift)
    val operations = remember(data, id, period) { data.operations.filter { it.date in period && (it.accountId == id || it.toAccountId == id) } }
    val (came, gone) = remember(operations) { operations.mapNotNull { it.flow(id) }.partition { it.incoming } }
    val flows = when (tab) {
        CardTab.INCOME -> came
        CardTab.EXPENSE -> gone
        CardTab.ALL -> came + gone
    }
    Page({ BackBar(account.name, nav::back) { IconAction(R.drawable.ic_edit, "Редактировать счёт", { nav.go(Route.EditAccount(id)) }) } }) {
        LazyColumn(contentPadding = PaddingValues(start = 16.dp, end = 16.dp, bottom = 32.dp)) {
            item(key = "state") { StatePanel(state) }
            item(key = "period") {
                PeriodBar(shift, { shift = it }, Modifier.padding(top = 8.dp))
                Segments(
                    listOf(CardTab.INCOME to "Доходы", CardTab.EXPENSE to "Расходы", CardTab.ALL to "Всё"), tab, { tab = it },
                    Modifier.fillMaxWidth().padding(top = 6.dp, bottom = 12.dp),
                )
            }
            item(key = "chart") {
                Panel(padding = PaddingValues(16.dp)) {
                    if (tab == CardTab.ALL) {
                        // У долга корректировка меняет сам долг: вырос долг, значит денег стало меньше.
                        val adjusted = operations.filter { it.type == OpType.ADJUSTMENT }.sumOf { it.amount + it.interestPart }
                        Turnover(came.sumOf { it.sum }, gone.sumOf { it.sum }, if (account.type.isLiability) -adjusted else adjusted, account.currency)
                    } else {
                        Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
                            Donut(data.slices(byCategory(flows), 7, Ui.colors), if (tab == CardTab.EXPENSE) "Расходы" else "Доходы", account.currency)
                        }
                    }
                }
            }
            item(key = "order") {
                Segments(
                    listOf(false to "По категориям", true to "По дням"), byDays, { actions.set(Keys.ACCOUNT_BY_DAYS, it) },
                    Modifier.fillMaxWidth().padding(vertical = 12.dp),
                )
            }
            val adjustments = if (tab == CardTab.ALL) operations.filter { it.type == OpType.ADJUSTMENT } else emptyList()
            when {
                flows.isEmpty() && adjustments.isEmpty() -> item(key = "none") {
                    Panel {
                        Empty(
                            when (tab) { CardTab.INCOME -> "Доходов нет"; CardTab.EXPENSE -> "Расходов нет"; CardTab.ALL -> "Операций нет" },
                            "По этому счёту за период ничего не записано.",
                        )
                    }
                }
                byDays -> {
                    val sums = flows.groupBy { it.operation.date }
                    val days = (flows.map { it.operation } + adjustments).groupBy { it.date }.toSortedMap(reverseOrder())
                    items(days.entries.toList(), key = { "day-${it.key}" }) { (date, list) ->
                        DayBlock(date, list, date.toEpochDay() !in closed, { closed = closed.toggled(date) }, Modifier.animateItem(), seenFrom = id, mixed = tab == CardTab.ALL) {
                            DaySums(sums[date].orEmpty(), signed = tab == CardTab.ALL, account.currency)
                        }
                    }
                }
                tab == CardTab.ALL -> {
                    categoryRows("Пришло", "came", byCategory(came), account.currency, id) { Ui.colors.income }
                    categoryRows("Ушло", "gone", byCategory(gone), account.currency, id) { Ui.colors.expense }
                    if (adjustments.isNotEmpty()) {
                        item(key = "adjustments") { SectionTitle("Корректировки", Modifier.padding(top = 0.dp).animateItem()) }
                        items(adjustments.sortedWith(NEWEST_FIRST), key = { "adjustment-${it.id}" }) {
                            Panel(Modifier.animateItem().padding(bottom = 8.dp)) { OperationRow(it, showDate = true, seenFrom = id) }
                        }
                    }
                }
                else -> categoryRows(null, "own", byCategory(flows), account.currency, id) { null }
            }
        }
    }
}

private fun LazyListScope.categoryRows(title: String?, group: String, sums: List<CategorySum>, currency: String, accountId: Long, tone: @Composable () -> Color?) {
    if (sums.isEmpty()) return
    if (title != null) item(key = group) { SectionTitle(title, Modifier.animateItem()) }
    items(sums, key = { "$group-${it.categoryId}" }) { CategoryBlock(it, currency, Modifier.animateItem(), seenFrom = accountId, tone = tone()) }
}

/** Итоги дня: [signed], когда рядом стоят и доходы, и расходы. */
@Composable
private fun DaySums(flows: List<Flow>, signed: Boolean, currency: String) {
    val (came, gone) = flows.partition { it.incoming }.let { (a, b) -> a.sumOf { it.sum } to b.sumOf { it.sum } }
    val style = Ui.tabular(Ui.strong)
    if (!signed) {
        Text(money(came + gone, currency), style = style, color = Ui.colors.text)
        return
    }
    if (came > 0) Text(money(came, currency, plus = true), style = style, color = Ui.colors.income)
    if (gone > 0) Text(money(-gone, currency), style = style, color = Ui.colors.expense, modifier = Modifier.padding(start = 10.dp))
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun StatePanel(state: AccountState) {
    val account = state.account
    val nav = nav
    val actions = actions
    var checking by remember { mutableStateOf(false) }
    var accruing by remember { mutableStateOf(false) }
    val debt = account.type.isLiability
    Panel(padding = PaddingValues(16.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Badge(account.icon, account.color, 54.dp, off = account.archived)
            Column(Modifier.weight(1f).padding(start = 14.dp)) {
                Text(if (debt) "Долг вместе с процентами" else "Баланс", style = Ui.small, color = Ui.colors.soft)
                FitText(money(if (debt) state.owed else state.balance, account.currency), Ui.hero, color = if (!debt && state.balance < 0) Ui.colors.expense else Ui.colors.text)
            }
        }
        if (debt) {
            Row(Modifier.padding(top = 14.dp)) {
                Figure(if (state.overpaid > 0) "Переплата" else "Основной долг", if (state.overpaid > 0) state.overpaid else state.debt, account.currency, Modifier.weight(1f))
                Figure("Проценты", state.interest, account.currency, Modifier.weight(1f))
                if (account.type == AccountType.CREDIT_CARD) Figure("Доступно", state.available, account.currency, Modifier.weight(1f), if (state.available < 0) Ui.colors.expense else Ui.colors.text)
            }
            if (account.type == AccountType.LOAN && account.loanAmount > 0) {
                val paid = (account.loanAmount - state.debt).coerceIn(0, account.loanAmount)
                Progress(paid.toFloat() / account.loanAmount, Modifier.padding(top = 14.dp))
                Text(
                    "Выплачено ${money(paid, account.currency)} из ${money(account.loanAmount, account.currency)}" + if (account.loanRate.isNotBlank()) ", ставка ${account.loanRate}" else "",
                    style = Ui.small, color = Ui.colors.soft, modifier = Modifier.padding(top = 6.dp),
                )
            }
        }
        if (account.note.isNotBlank()) Text(account.note, style = Ui.small, color = Ui.colors.soft, modifier = Modifier.padding(top = 10.dp))
        if (account.archived) {
            SoftButton("Вернуть из архива", { actions.act { restoreAccount(account.id) } }, Modifier.fillMaxWidth().padding(top = 14.dp), R.drawable.ic_archive)
        } else {
            FlowRow(Modifier.fillMaxWidth().padding(top = 14.dp), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                if (debt) {
                    SoftButton("Погасить", { nav.go(Route.Add(2, account.id)) }, icon = R.drawable.ic_repay)
                    SoftButton("Начислить проценты", { accruing = true }, icon = R.drawable.ic_percent)
                }
                SoftButton(if (debt) "Сверить долг" else "Сверить остаток", { checking = true }, icon = R.drawable.ic_balance)
            }
        }
    }
    if (checking) {
        val now = if (debt) state.debt else state.balance
        AmountSheet(
            if (debt) "Долг на самом деле" else "Остаток на самом деле", now, account.currency,
            { actions.act { adjust(account.id, it - now) } }, { checking = false }, allowNegative = true,
            hint = "Разница запишется корректировкой. В расходы и бюджеты она не попадёт.",
        )
    }
    if (accruing) {
        AmountSheet(
            "Начисленные проценты", 0, account.currency,
            { if (it > 0) actions.act { accrueInterest(account.id, it, today) } }, { accruing = false },
            hint = "Обязательство вырастет, а сумма сразу запишется расходом в «Проценты и комиссии».",
        )
    }
}
