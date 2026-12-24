package app.exchequer.ui.plans

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.exchequer.R
import app.exchequer.data.OpType
import app.exchequer.data.Repeat
import app.exchequer.data.Scheduled
import app.exchequer.ui.Dates
import app.exchequer.ui.Route
import app.exchequer.ui.Ui
import app.exchequer.ui.actions
import app.exchequer.ui.ledger
import app.exchequer.ui.money
import app.exchequer.ui.nav
import app.exchequer.ui.operation.text
import app.exchequer.ui.parts.BackBar
import app.exchequer.ui.parts.Badge
import app.exchequer.ui.parts.Empty
import app.exchequer.ui.parts.IconAction
import app.exchequer.ui.parts.IconDisc
import app.exchequer.ui.parts.Page
import app.exchequer.ui.parts.Panel
import app.exchequer.ui.parts.Toggle

/** Запланированные операции: ждут своей даты и до неё ни на что не влияют. */
@Composable
fun PlansScreen() {
    val data = ledger
    val nav = nav
    Page({ BackBar("Запланированные операции", nav::back) { IconAction(R.drawable.ic_plus, "Добавить операцию", { nav.go(Route.Add()) }) } }) {
        LazyColumn(contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 32.dp)) {
            if (data.scheduled.isEmpty()) {
                item { Panel { Empty("Пока ничего не запланировано", "Добавьте операцию с повтором или с будущей датой: аренду, подписку, платёж по кредиту.") } }
            }
            items(data.scheduled, key = { it.id }) { PlanRow(it) }
        }
    }
}

@Composable
private fun PlanRow(plan: Scheduled) {
    val data = ledger
    val nav = nav
    val actions = actions
    val category = data.category(plan.categoryId)
    val account = data.account(plan.accountId)
    val on = plan.active
    Panel(Modifier.padding(bottom = 10.dp), onClick = { nav.go(Route.EditPlan(plan.id)) }) {
        Row(Modifier.fillMaxWidth().heightIn(min = 84.dp).padding(start = 14.dp, end = 10.dp, top = 10.dp, bottom = 10.dp), verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.size(48.dp).alpha(if (on || category != null) 1f else 0.5f), contentAlignment = Alignment.Center) {
                if (category != null) Badge(category.icon, category.color, 48.dp, off = !on) else IconDisc(R.drawable.ic_transfer)
            }
            Column(Modifier.weight(1f).padding(horizontal = 12.dp)) {
                Text(data.titleOf(plan), style = Ui.strong, color = if (on) Ui.colors.text else Ui.colors.soft, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(
                    money(if (plan.type == OpType.EXPENSE) -plan.amount else plan.amount, account?.currency ?: "RUB", plus = plan.type == OpType.INCOME),
                    style = Ui.medium,
                    color = when {
                        !on -> Ui.colors.soft
                        plan.type == OpType.INCOME -> Ui.colors.income
                        plan.type == OpType.EXPENSE -> Ui.colors.expense
                        else -> Ui.colors.text
                    },
                )
                // Перевод без примечания уже назван по счетам, повторять их незачем.
                val where = when {
                    plan.type != OpType.TRANSFER -> account?.name
                    plan.note.isNotBlank() -> "${account?.name} → ${data.account(plan.toAccountId)?.name}"
                    else -> null
                }
                val period = if (plan.repeat == Repeat.NEVER) "Один раз" else plan.repeat.text(plan.customDays)
                Text(listOfNotNull(where, period).joinToString(" · "), style = Ui.small, color = Ui.colors.soft, maxLines = 1, overflow = TextOverflow.Ellipsis)
                val next = plan.nextDate
                Text(
                    when {
                        next == null -> "Завершена"
                        on -> "Следующая: ${Dates.relative(next, data.today)}"
                        else -> "Выключена"
                    },
                    style = Ui.small, color = Ui.colors.soft,
                )
            }
            Toggle(on, { value -> actions.act { setScheduledActive(plan, value) } })
        }
    }
}
