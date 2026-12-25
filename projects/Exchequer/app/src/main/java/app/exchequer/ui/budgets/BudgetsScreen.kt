package app.exchequer.ui.budgets

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.exchequer.R
import app.exchequer.data.BudgetRule
import app.exchequer.data.Cycle
import app.exchequer.data.Ledger
import app.exchequer.domain.BudgetEngine
import app.exchequer.domain.BudgetPlan
import app.exchequer.domain.DateRange
import app.exchequer.ui.Dates
import app.exchequer.ui.Route
import app.exchequer.ui.Ui
import app.exchequer.ui.actions
import app.exchequer.ui.finance.main
import app.exchequer.ui.finance.usage
import app.exchequer.ui.ledger
import app.exchequer.ui.money
import app.exchequer.ui.nav
import app.exchequer.ui.parts.BackBar
import app.exchequer.ui.parts.Empty
import app.exchequer.ui.parts.FitText
import app.exchequer.ui.parts.Movable
import app.exchequer.ui.parts.Page
import app.exchequer.ui.parts.Panel
import app.exchequer.ui.parts.Progress
import app.exchequer.ui.parts.Reorder
import app.exchequer.ui.parts.SectionTitle
import app.exchequer.ui.parts.TextAction
import app.exchequer.ui.parts.holdToMove
import app.exchequer.ui.parts.percent
import app.exchequer.ui.parts.rememberReorder
import app.exchequer.ui.parts.swapped
import app.exchequer.ui.plural

/** Все бюджеты: средний на период, список по частоте обновления, ниже выключенные и архив. */
@Composable
fun BudgetsScreen() {
    val data = ledger
    val nav = nav
    val actions = actions
    val period = data.period
    // Порядок меняется сразу под пальцем, а в базу пишется, когда карточку отпустили.
    var plans by remember(data) { mutableStateOf(data.engine.plans.filter { !it.budget.archived }) }
    val (running, idle) = plans.partition { it.runsAt(data.today) }
    val groups = Cycle.entries.map { cycle -> running.filter { it.ruleAt(data.today).rule.cycle == cycle } }
    val list = rememberLazyListState()
    val reorder = rememberReorder(
        list, (groups + listOf(idle)).map { group -> group.map { it.budget.id } },
        onMove = { a, b -> plans = plans.swapped(a, b) { it.budget.id } },
        onDone = { actions.act { reorderBudgets(plans.map { it.budget.id }) } },
    )
    val archived = data.engine.plans.filter { it.budget.archived }
    val average = remember(data) { data.engine.average(period) }
    Page({ BackBar("Бюджеты", nav::back) }) {
        Box(Modifier.fillMaxSize()) {
            LazyColumn(state = list, contentPadding = PaddingValues(start = 16.dp, end = 16.dp, bottom = 104.dp)) {
                item(key = "average") {
                    Panel(padding = PaddingValues(16.dp)) {
                        Text("Ваш средний бюджет на расчётный период ${Dates.rangeFull(period)}", style = Ui.small, color = Ui.colors.soft)
                        if (average.isEmpty()) Text("Работающих бюджетов нет", style = Ui.strong, color = Ui.colors.text, modifier = Modifier.padding(top = 4.dp))
                        average.forEach { (currency, sum) -> FitText(money(sum, currency), Ui.hero) }
                    }
                }
                for ((cycle, group) in Cycle.entries zip groups) {
                    if (group.isEmpty()) continue
                    item(key = "group-$cycle") {
                        val monthly = group.groupBy { it.budget.currency }
                            .map { (currency, plans) -> money(plans.sumOf { BudgetEngine.perPeriod(it.ruleAt(data.today).rule, period) }, currency) }
                        SectionTitle(cycle.title, trailing = "≈ ${monthly.joinToString()} за период")
                    }
                    items(group, key = { it.budget.id }) { Movable(reorder, it.budget.id) { BudgetRow(it, period, reorder) } }
                }
                if (idle.isNotEmpty()) {
                    item(key = "idle") { SectionTitle("Не действуют") }
                    items(idle, key = { it.budget.id }) { Movable(reorder, it.budget.id) { BudgetRow(it, period, reorder) } }
                }
                if (running.isEmpty() && idle.isEmpty()) {
                    item(key = "empty") {
                        Panel(Modifier.padding(top = 16.dp)) { Empty("Бюджетов пока нет", "Нажмите «+», задайте лимит и отметьте категории, за которыми нужно следить.") }
                    }
                }
                if (archived.isNotEmpty()) {
                    item(key = "archive") { SectionTitle("Архив") }
                    items(archived, key = { it.budget.id }) { plan ->
                        Panel(Modifier.padding(bottom = 8.dp)) {
                            Row(Modifier.padding(start = 14.dp, end = 4.dp, top = 6.dp, bottom = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                                BudgetBadge(data.engine.categoriesOf(plan, plan.ruleAt(data.today), data.today), 36.dp, off = true)
                                Text(plan.budget.name, style = Ui.medium, color = Ui.colors.soft, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f).padding(start = 12.dp))
                                TextAction("Вернуть", { actions.act { setBudgetArchived(plan.budget, false, data.billing) } })
                            }
                        }
                    }
                }
            }
            Box(
                Modifier.align(Alignment.BottomEnd).padding(20.dp).shadow(6.dp, CircleShape).size(60.dp)
                    .clip(CircleShape).background(Ui.colors.accent).clickable(onClickLabel = "Создать бюджет") { nav.go(Route.EditBudget()) },
                contentAlignment = Alignment.Center,
            ) { Icon(painterResource(R.drawable.ic_plus), "Создать бюджет", Modifier.size(28.dp), tint = Ui.colors.onAccent) }
        }
    }
}

@Composable
private fun BudgetRow(plan: BudgetPlan, period: DateRange, reorder: Reorder) {
    val data = ledger
    val nav = nav
    val rule = plan.ruleAt(data.today)
    val on = plan.runsAt(data.today)
    val view = if (on) data.engine.view(plan, period) else null
    Panel(Modifier.padding(bottom = 10.dp), PaddingValues(14.dp), Modifier.holdToMove(reorder, plan.budget.id), onClick = { nav.go(Route.EditBudget(plan.budget.id)) }) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            BudgetBadge(data.engine.categoriesOf(plan, rule, data.today), 56.dp, off = !on)
            Column(Modifier.weight(1f).padding(horizontal = 12.dp)) {
                Text(plan.budget.name, style = Ui.strong, color = if (on) Ui.colors.text else Ui.colors.soft, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(
                    if (rule.rule.onlyReceived && view != null) "Остатки других: ${money(view.cycle.limit, plan.budget.currency)}" else data.limitText(plan),
                    style = Ui.body, color = if (on) Ui.colors.text else Ui.colors.soft,
                )
                val end = plan.budget.endDate
                val note = when {
                    end != null && end < data.today -> "Закончился ${Dates.full(end)}"
                    plan.budget.startDate > data.today -> "Начнётся ${Dates.full(plan.budget.startDate)}"
                    !rule.rule.active -> "Выключен"
                    end != null -> "До ${Dates.full(end)}"
                    else -> null
                }
                if (note != null) Text(note, style = Ui.small, color = Ui.colors.soft)
                data.heirNames(plan.budget, rule.rule)?.let { Text("Остаток → $it", style = Ui.small, color = Ui.colors.soft, maxLines = 2, overflow = TextOverflow.Ellipsis) }
            }
            if (view != null) {
                val (spent, limit) = view.main(data.today)
                Text(percent(usage(spent, limit).toDouble()), style = Ui.figure, color = if (spent > limit) Ui.colors.expense else Ui.colors.text)
            }
        }
        if (view != null) view.main(data.today).let { (spent, limit) -> Progress(usage(spent, limit), Modifier.padding(top = 10.dp)) }
    }
}

/** Лимит словами: «10 000 ₽ / месяц» или «Только остатки других». */
fun Ledger.limitText(plan: BudgetPlan): String {
    val rule = plan.ruleAt(today).rule
    return if (rule.onlyReceived) "Только остатки других" else "${money(rule.amount, plan.budget.currency)} / ${rule.per}"
}

val Cycle.title: String
    get() = when (this) {
        Cycle.DAY -> "Ежедневно"
        Cycle.WEEK -> "Еженедельно"
        Cycle.MONTH -> "Ежемесячно"
        Cycle.YEAR -> "Ежегодно"
        Cycle.CUSTOM -> "Свой период"
    }

val BudgetRule.per: String
    get() = when (cycle) {
        Cycle.DAY -> "день"
        Cycle.WEEK -> "неделя"
        Cycle.MONTH -> "месяц"
        Cycle.YEAR -> "год"
        Cycle.CUSTOM -> plural(customDays, "день", "дня", "дней")
    }
