package app.exchequer.ui.operation

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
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
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.exchequer.R
import app.exchequer.data.Category
import app.exchequer.data.CategoryKind
import app.exchequer.data.OpType
import app.exchequer.data.Repeat
import app.exchequer.ui.Route
import app.exchequer.ui.Ui
import app.exchequer.ui.actions
import app.exchequer.ui.ledger
import app.exchequer.ui.nav
import app.exchequer.ui.parts.AppBar
import app.exchequer.ui.parts.AskDialog
import app.exchequer.ui.parts.BackBar
import app.exchequer.ui.parts.Badge
import app.exchequer.ui.parts.CardShape
import app.exchequer.ui.parts.Empty
import app.exchequer.ui.parts.IconAction
import app.exchequer.ui.parts.Page
import app.exchequer.ui.parts.Segments
import app.exchequer.ui.parts.TextAction
import app.exchequer.ui.parts.withFont

/** Добавление операции: выбор категории расхода или дохода либо перевод между счетами. */
@Composable
fun AddScreen(startTab: Int, toAccount: Long) {
    val data = ledger
    val nav = nav
    var tab by rememberSaveable { mutableIntStateOf(startTab) }
    val transfer = rememberSaveable(saver = OperationForm.Saver) {
        OperationForm(OpType.TRANSFER, data.today).apply { targetId = toAccount.takeIf { it != 0L } }
    }
    Page({ AppBar("Добавить операцию", left = { TextAction("Отмена", nav::back) }) }) {
        Segments(listOf(0 to "Расходы", 1 to "Доходы", 2 to "Переводы"), tab, { tab = it }, Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp))
        if (tab == 2) {
            val finish = rememberSave(transfer)
            OperationEditor(transfer, FormMode.NEW) { finish(it) }
        } else {
            val kind = if (tab == 0) CategoryKind.EXPENSE else CategoryKind.INCOME
            CategoryGrid(data.categories(kind), Modifier.weight(1f), onSettings = { nav.go(Route.Categories(tab == 1)) }) {
                nav.go(Route.NewOperation(tab == 1, it.id))
            }
        }
    }
}

/** Сохраняет новую операцию или план и закрывает ввод. */
@Composable
private fun rememberSave(form: OperationForm): (FormResult) -> Unit {
    val actions = actions
    val nav = nav
    val today = ledger.today
    return remember(form, today) {
        { result ->
            actions.act {
                if (form.repeat == Repeat.NEVER && form.date <= today) save(form.draft(0, result.interestPart, result.toAmount))
                else addScheduled(form.plan(result.toAmount), result.pastDates)
            }
            nav.leaveAdding()
        }
    }
}

@Composable
fun NewOperationScreen(type: OpType, categoryId: Long) {
    val data = ledger
    val nav = nav
    val form = rememberSaveable(saver = OperationForm.Saver) { OperationForm(type, data.today).apply { this.categoryId = categoryId } }
    val finish = rememberSave(form)
    Page({ BackBar("Добавить операцию", nav::back) }) { OperationEditor(form, FormMode.NEW) { finish(it) } }
}

/** Правка совершённой операции: история меняется только здесь, вручную. */
@Composable
fun EditOperationScreen(id: Long) {
    val data = ledger
    val nav = nav
    val actions = actions
    val operation = data.operations.firstOrNull { it.id == id }
    // Операцию могли удалить, пока экран был в истории.
    if (operation == null) {
        Page({ BackBar("Операция", nav::back) }) { Empty("Операции больше нет", "Она удалена.") }
        return
    }
    val form = rememberSaveable(id, saver = OperationForm.Saver) { OperationForm.of(operation, data) }
    var deleting by remember { mutableStateOf(false) }
    Page({ BackBar(operation.type.screenTitle, nav::back) { IconAction(R.drawable.ic_trash, "Удалить операцию", { deleting = true }, tint = Ui.colors.expense) } }) {
        OperationEditor(form, FormMode.EDIT, id) { result ->
            actions.act {
                if (operation.type == OpType.ADJUSTMENT) save(form.draft(id, operation.interestPart, null).copy(amount = operation.amount))
                else save(form.draft(id, result.interestPart, result.toAmount))
            }
            nav.back()
        }
    }
    if (deleting) {
        AskDialog(
            "Удалить операцию?", "Она исчезнет из истории, балансы и бюджеты пересчитаются. Вернуть её нельзя." + if (form.commission > 0) " Комиссия за перевод тоже удалится." else "",
            yes = "Удалить", danger = true, onNo = { deleting = false },
            onYes = {
                actions.act { deleteOperation(id) }
                nav.back()
            },
        )
    }
}

private val OpType.screenTitle: String
    get() = when (this) {
        OpType.EXPENSE -> "Расход"
        OpType.INCOME -> "Доход"
        OpType.TRANSFER -> "Перевод"
        OpType.REPAYMENT -> "Погашение долга"
        OpType.INTEREST -> "Начисленные проценты"
        OpType.ADJUSTMENT -> "Корректировка"
    }

/** Правка запланированной операции меняет только будущие, уже созданные остаются как были. */
@Composable
fun EditPlanScreen(id: Long) {
    val data = ledger
    val nav = nav
    val actions = actions
    val plan = data.scheduled.firstOrNull { it.id == id }
    if (plan == null) {
        Page({ BackBar("Запланированная операция", nav::back) }) { Empty("Операция уже выполнена", "Разовые операции после выполнения уходят в историю.") }
        return
    }
    val form = rememberSaveable(id, saver = OperationForm.Saver) { OperationForm.of(plan, data.today) }
    var deleting by remember { mutableStateOf(false) }
    Page({ BackBar("Запланированная операция", nav::back) { IconAction(R.drawable.ic_trash, "Удалить запланированную операцию", { deleting = true }, tint = Ui.colors.expense) } }) {
        OperationEditor(form, FormMode.PLAN) { result ->
            val moved = form.date != plan.nextDate || form.repeat != plan.repeat || form.customDays != plan.customDays
            val edited = form.plan(result.toAmount).copy(
                // Завершённый план с новой датой снова начинает работать, выключенный остаётся выключенным.
                id = id, active = plan.active || (plan.nextDate == null && moved),
                // Если дату и период не трогали, точка отсчёта прежняя: 31-е число не съедет на 28-е.
                startDate = if (moved) form.date else plan.startDate,
            )
            actions.act {
                updateScheduled(edited)
                runDue(data.today)
            }
            nav.back()
        }
    }
    if (deleting) {
        AskDialog(
            "Удалить запланированную операцию?", "Будущих операций по ней не будет. Уже совершённые останутся в истории.",
            yes = "Удалить", danger = true, onNo = { deleting = false },
            onYes = {
                actions.act { deleteScheduled(id) }
                nav.back()
            },
        )
    }
}

/** Сетка круглых значков категорий. [onSettings]: последним пунктом показать «Настройки». */
@Composable
fun CategoryGrid(categories: List<Category>, modifier: Modifier = Modifier, chosen: Long? = null, onSettings: (() -> Unit)? = null, onPick: (Category) -> Unit) {
    LazyVerticalGrid(GridCells.Adaptive(82.dp.withFont()), modifier.fillMaxWidth(), contentPadding = PaddingValues(start = 8.dp, end = 8.dp, top = 8.dp, bottom = 32.dp)) {
        items(categories, key = { it.id }) { category ->
            GridCell(category.name, { onPick(category) }) { Badge(category.icon, category.color, 62.dp, selected = category.id == chosen) }
        }
        if (onSettings != null) {
            item(key = "settings") {
                GridCell("Настройки", onSettings) {
                    Box(Modifier.size(62.dp).clip(CircleShape).background(Ui.colors.inset), contentAlignment = Alignment.Center) {
                        Icon(painterResource(R.drawable.ic_settings), null, Modifier.size(28.dp), tint = Ui.colors.accent)
                    }
                }
            }
        }
    }
}

@Composable
private fun GridCell(name: String, onClick: () -> Unit, icon: @Composable () -> Unit) {
    Column(
        Modifier.fillMaxWidth().heightIn(min = 114.dp).clip(CardShape).clickable(onClick = onClick).padding(horizontal = 3.dp, vertical = 8.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        icon()
        Text(name, style = Ui.tiny, color = Ui.colors.text, textAlign = TextAlign.Center, maxLines = 2, overflow = TextOverflow.Ellipsis, modifier = Modifier.padding(top = 6.dp))
    }
}
