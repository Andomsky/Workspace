package app.exchequer.ui.operation

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CheckboxDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.focusTarget
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.exchequer.R
import app.exchequer.data.Account
import app.exchequer.data.AccountType
import app.exchequer.data.Category
import app.exchequer.data.CategoryKind
import app.exchequer.data.Ledger
import app.exchequer.data.OpType
import app.exchequer.data.Repeat
import app.exchequer.domain.AccountState
import app.exchequer.domain.Balances
import app.exchequer.domain.Calculator
import app.exchequer.domain.Notes
import app.exchequer.domain.Recurrence
import app.exchequer.domain.interestShare
import app.exchequer.ui.Dates
import app.exchequer.ui.Route
import app.exchequer.ui.Ui
import app.exchequer.ui.actions
import app.exchequer.ui.ledger
import app.exchequer.ui.money
import app.exchequer.ui.nav
import app.exchequer.ui.parts.AccountSheet
import app.exchequer.ui.parts.AmountSheet
import app.exchequer.ui.parts.AskDialog
import app.exchequer.ui.parts.Badge
import app.exchequer.ui.parts.BottomArea
import app.exchequer.ui.parts.CalculatorPad
import app.exchequer.ui.parts.CalculatorValue
import app.exchequer.ui.parts.CardShape
import app.exchequer.ui.parts.DateDialog
import app.exchequer.ui.parts.Divider
import app.exchequer.ui.parts.FieldRow
import app.exchequer.ui.parts.InputRow
import app.exchequer.ui.parts.Panel
import app.exchequer.ui.parts.Sheet
import app.exchequer.ui.parts.StepButton
import java.time.LocalDate

/** Новая операция, правка совершённой или правка запланированной. */
enum class FormMode { NEW, EDIT, PLAN }

/** Что вышло из формы. [pastDates]: прошедшие даты повтора, за которые операции создаются сразу. */
class FormResult(val interestPart: Long, val toAmount: Long?, val pastDates: List<LocalDate>)

private enum class Field { SUM, CREDITED, NONE }

private enum class Ask { NOTHING, INTEREST, PAST }

/**
 * Тело формы вместе с калькулятором и нижней кнопкой. Кнопка подсказывает, чего не хватает,
 * и по нажатию ведёт к этому полю.
 */
@Composable
fun ColumnScope.OperationEditor(form: OperationForm, mode: FormMode, editedId: Long = 0, onSave: (FormResult) -> Unit) {
    val data = ledger
    val actions = actions
    val nav = nav
    // Сюда уходит фокус, когда писать закончили. clearFocus() не годится: Android 8 тут же возвращает фокус полю вместе с клавиатурой.
    val aside = remember { FocusRequester() }
    val transfer = form.type == OpType.TRANSFER
    val fixed = form.type == OpType.INTEREST || form.type == OpType.ADJUSTMENT
    val source = data.account(form.accountId)
    val target = data.account(form.targetId)

    var field by rememberSaveable { mutableStateOf(if (mode == FormMode.NEW && !transfer) Field.SUM else Field.NONE) }
    var pickSource by remember { mutableStateOf(false) }
    var pickTarget by remember { mutableStateOf(false) }
    var pickCategory by remember { mutableStateOf(false) }
    var pickDate by remember { mutableStateOf(false) }
    var pickRepeat by remember { mutableStateOf(false) }
    var editCommission by remember { mutableStateOf(false) }
    var editInterest by remember { mutableStateOf(false) }
    var ask by remember { mutableStateOf(Ask.NOTHING) }
    var chosenPast by remember { mutableStateOf(emptySet<LocalDate>()) }

    fun open(next: Field) {
        aside.requestFocus()
        field = next
    }

    val twoCurrencies = transfer && source != null && target != null && source.currency != target.currency
    val paid = if (twoCurrencies) form.received else form.amount
    // Проценты считаем так, будто исправляемого платежа ещё не было.
    val debtBefore = remember(data, form.targetId, editedId) { data.debtWithout(editedId, target) }
    val hasInterest = debtBefore != null && debtBefore.interest > 0
    val interest = when {
        debtBefore == null -> 0
        form.interest != null -> minOf(form.interest!!, paid)
        else -> interestShare(paid, debtBefore, target?.interestFirst ?: true)
    }
    val upcoming = mode == FormMode.NEW && (form.repeat != Repeat.NEVER || form.date > data.today)

    fun result(past: List<LocalDate> = emptyList()) = FormResult(interest, if (twoCurrencies) form.received else null, past)

    fun submit(interestAsked: Boolean = false) {
        if (hasInterest && target?.interestFirst == null && form.interest == null && !interestAsked) {
            ask = Ask.INTEREST
            return
        }
        if (mode == FormMode.NEW && form.repeat != Repeat.NEVER && form.date <= data.today) {
            val past = Recurrence(form.date, form.repeat, form.customDays, form.endDate).between(form.date, data.today)
            if (past.size > 1 || past.firstOrNull() != data.today) {
                chosenPast = past.toSet()
                ask = Ask.PAST
                return
            }
            onSave(result(past))
            return
        }
        onSave(result())
    }

    Spacer(Modifier.focusRequester(aside).focusTarget())
    Column(Modifier.weight(1f).fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = 16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Spacer(Modifier.height(0.dp))
        if (transfer) {
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                AccountSquare("Откуда", source, Modifier.weight(1f)) { pickSource = true }
                Icon(painterResource(R.drawable.ic_arrow), null, Modifier.padding(horizontal = 10.dp).size(24.dp), tint = Ui.colors.soft)
                AccountSquare("Куда", target, Modifier.weight(1f)) { pickTarget = true }
            }
            if (source != null && target != null) {
                Panel {
                    SumRow(if (twoCurrencies) "Списать" else "Сумма", form.sum, { form.sum = it }, source.currency, field == Field.SUM) { open(Field.SUM) }
                    if (twoCurrencies) {
                        Divider()
                        SumRow("Зачислить", form.credited, { form.credited = it }, target.currency, field == Field.CREDITED) { open(Field.CREDITED) }
                    }
                }
                Panel {
                    if (hasInterest) {
                        FieldRow(
                            "В счёт процентов", value = money(interest, target.currency), icon = R.drawable.ic_percent,
                            hint = "В счёт долга: ${money((paid - interest).coerceAtLeast(0), target.currency)}", onClick = { editInterest = true },
                        )
                        Divider()
                    }
                    FieldRow(
                        "Комиссия", icon = R.drawable.ic_wallet, value = if (form.commission > 0) money(form.commission, source.currency) else "Нет",
                        hint = "Запишется отдельным расходом".takeIf { form.commission > 0 }, onClick = { editCommission = true },
                    )
                }
            }
        } else {
            val category = data.category(form.categoryId)
            Panel {
                Row(Modifier.fillMaxWidth().padding(14.dp), verticalAlignment = Alignment.CenterVertically) {
                    Column(
                        Modifier.width(96.dp).clip(CardShape).clickable(enabled = !fixed, onClickLabel = "Изменить категорию") { pickCategory = true }.padding(vertical = 4.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                    ) {
                        Badge(category?.icon ?: "coins", category?.color ?: 0xFF9A9087.toInt(), 60.dp)
                        Text(
                            if (form.type == OpType.ADJUSTMENT) "Корректировка" else category?.name ?: "Категория",
                            style = Ui.small, color = Ui.colors.text, textAlign = TextAlign.Center, maxLines = 2, overflow = TextOverflow.Ellipsis, modifier = Modifier.padding(top = 6.dp),
                        )
                    }
                    val editable = form.type != OpType.ADJUSTMENT
                    CalculatorValue(
                        form.sum, source?.currency ?: data.currency,
                        if (editable) ({ form.sum = it; if (field != Field.SUM) open(Field.SUM) }) else null,
                        Modifier.weight(1f).clip(CardShape).clickable(enabled = editable, onClickLabel = "Ввести сумму") { open(Field.SUM) }.padding(horizontal = 8.dp, vertical = 14.dp),
                        active = field == Field.SUM,
                    )
                }
            }
            Panel {
                FieldRow(
                    "Счёт", value = source?.name ?: "Не выбран", valueColor = if (source == null) Ui.colors.expense else Ui.colors.text, icon = R.drawable.ic_wallet,
                    lead = source?.let { { Badge(it.icon, it.color, 36.dp) } }, onClick = if (fixed) null else ({ pickSource = true }),
                )
            }
        }
        if (!transfer || (source != null && target != null)) {
            Panel {
                FieldRow(
                    if (mode == FormMode.PLAN) "Ближайшая дата" else "Дата", icon = R.drawable.ic_calendar, value = Dates.relative(form.date, data.today),
                    hint = "До этого дня операция ждёт в запланированных".takeIf { mode == FormMode.NEW && form.date > data.today }, onClick = { pickDate = true },
                )
                if (mode != FormMode.EDIT) {
                    Divider()
                    FieldRow(
                        "Повтор", icon = R.drawable.ic_repeat, value = form.repeat.text(form.customDays),
                        hint = form.endDate?.let { "До ${Dates.full(it)}" }, onClick = { aside.requestFocus(); pickRepeat = true },
                    )
                }
            }
            NoteField(form, onStart = { field = Field.NONE }, onDone = { aside.requestFocus() })
        }
        Spacer(Modifier.height(4.dp))
    }

    val missing: Pair<String, () -> Unit>? = when {
        transfer && source == null -> "Выберите счёт списания" to { pickSource = true }
        transfer && target == null -> "Выберите счёт зачисления" to { pickTarget = true }
        form.type != OpType.ADJUSTMENT && form.amount <= 0 -> "Укажите сумму операции" to { open(Field.SUM) }
        twoCurrencies && form.received <= 0 -> "Укажите сумму зачисления" to { open(Field.CREDITED) }
        source == null -> (if (form.type == OpType.INCOME) "Выберите счёт зачисления" else "Выберите счёт списания") to { pickSource = true }
        else -> null
    }
    BottomArea {
        AnimatedVisibility(field != Field.NONE && (!transfer || (source != null && target != null))) {
            CalculatorPad(if (field == Field.CREDITED) form.credited else form.sum, { if (field == Field.CREDITED) form.credited = it else form.sum = it })
        }
        val ready = when {
            mode != FormMode.NEW -> "Сохранить"
            upcoming && form.date > data.today -> "Запланировать операцию"
            debtBefore != null -> "Погасить"
            transfer -> "Перевести"
            else -> "Добавить операцию"
        }
        StepButton(ready, { submit() }, missing)
    }

    if (pickSource) {
        val options = when {
            transfer -> data.liveAccounts.filter { it.type != AccountType.LOAN && it.id != form.targetId }
            else -> data.spendingAccounts
        }
        AccountSheet(if (form.type == OpType.INCOME) "Счёт зачисления" else "Счёт списания", options, form.accountId, {
            form.accountId = it.id
            // Сумма введена, счёт выбран: убираем клавиши, чтобы были видны дата, повтор и примечания.
            if (form.amount > 0) field = Field.NONE else if (!transfer || form.targetId != null) field = Field.SUM
        }, { pickSource = false }, onCreate = { nav.go(Route.EditAccount()) })
    }
    if (pickTarget) {
        AccountSheet("Счёт зачисления", data.liveAccounts.filter { it.id != form.accountId }, form.targetId, {
            if (it.id != form.targetId) form.interest = null
            form.targetId = it.id
            if (form.accountId != null && form.amount == 0L) field = Field.SUM
        }, { pickTarget = false }, onCreate = { nav.go(Route.EditAccount()) })
    }
    if (pickCategory) {
        val kind = if (form.type == OpType.INCOME) CategoryKind.INCOME else CategoryKind.EXPENSE
        CategorySheet(data.categories(kind), form.categoryId, { form.categoryId = it.id }, { pickCategory = false })
    }
    if (pickDate) {
        DateDialog(form.date, { form.date = it }, { pickDate = false }, min = data.today.takeIf { mode == FormMode.PLAN }, max = data.today.takeIf { mode == FormMode.EDIT })
    }
    if (pickRepeat) RepeatSheet(form) { pickRepeat = false }
    if (editCommission && source != null) {
        AmountSheet("Комиссия", form.commission, source.currency, { form.commission = it }, { editCommission = false }, hint = "Спишется со счёта «${source.name}» и попадёт в категорию «Проценты и комиссии».")
    }
    if (editInterest && target != null && debtBefore != null) {
        AmountSheet("В счёт процентов", interest, target.currency, { form.interest = it.coerceIn(0, minOf(paid, debtBefore.interest)) }, { editInterest = false }, hint = "Накоплено процентов: ${money(debtBefore.interest, target.currency)}. Остальное пойдёт в долг.")
    }
    if (ask == Ask.INTEREST && target != null && debtBefore != null) {
        fun answer(first: Boolean) {
            ask = Ask.NOTHING
            actions.act { updateAccount(target.copy(interestFirst = first)) }
            form.interest = interestShare(paid, debtBefore, first)
            submit(interestAsked = true)
        }
        AskDialog(
            "Что гасить в первую очередь?",
            "По счёту «${target.name}» накоплены проценты: ${money(debtBefore.interest, target.currency)}. Выбор запомнится для этого счёта, изменить его можно в редакторе счёта.",
            yes = "Проценты", onYes = { answer(true) }, no = "Только долг", onNo = { answer(false) }, onDismiss = { ask = Ask.NOTHING }, choice = true,
        )
    }
    if (ask == Ask.PAST) {
        val dates = Recurrence(form.date, form.repeat, form.customDays, form.endDate).between(form.date, data.today)
        AskDialog(
            "Часть дат уже прошла", "Отметьте дни, за которые создать операции сейчас. Дальше они будут появляться по расписанию.",
            yes = "Создать", onYes = { ask = Ask.NOTHING; onSave(result(chosenPast.sorted())) }, onNo = { ask = Ask.NOTHING },
        ) {
            for (date in dates.asReversed()) {
                Row(
                    Modifier.fillMaxWidth().clip(CardShape).clickable { chosenPast = if (date in chosenPast) chosenPast - date else chosenPast + date },
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Checkbox(date in chosenPast, null, Modifier.padding(12.dp), colors = CheckboxDefaults.colors(checkedColor = Ui.colors.accent, checkmarkColor = Ui.colors.onAccent, uncheckedColor = Ui.colors.soft))
                    Text(Dates.day(date, data.today), style = Ui.medium, color = Ui.colors.text)
                }
            }
        }
    }
}

/** Состояние долга без операции [editedId], либо null, если это не долговой счёт. */
private fun Ledger.debtWithout(editedId: Long, account: Account?): AccountState? {
    if (account == null || !account.type.isLiability) return null
    return Balances.of(accounts, operations.filter { it.id != editedId }).state(account.id)
}

/**
 * Примечание со списком подсказок под полем: частые примечания этой же категории.
 * Список открывается вместе с клавиатурой и сужается, пока пишут.
 */
@Composable
private fun NoteField(form: OperationForm, onStart: () -> Unit, onDone: () -> Unit) {
    val data = ledger
    var writing by remember { mutableStateOf(false) }
    val view = remember { BringIntoViewRequester() }
    // Всю историю просматриваем, только когда до примечания дошло дело.
    val frequent = remember(data, form.type, form.categoryId, writing) {
        if (writing) Notes.frequent(data.operations, form.type, form.categoryId) else emptyList()
    }
    val shown = Notes.match(frequent, form.note)
    // Поле поднимается над клавиатурой вместе со списком, иначе подсказки остались бы под ней.
    val keyboard = WindowInsets.ime.getBottom(LocalDensity.current)
    LaunchedEffect(shown.size, keyboard) { if (shown.isNotEmpty()) view.bringIntoView() }
    Panel(Modifier.bringIntoViewRequester(view)) {
        InputRow(
            "Примечания", form.note, { form.note = it },
            Modifier.onFocusChanged {
                writing = it.hasFocus
                if (it.hasFocus) onStart()
            },
            placeholder = "Например, что купили", singleLine = false, maxLength = 500, style = Ui.body,
        )
        for (note in shown) {
            Divider(0.dp)
            Row(
                Modifier.fillMaxWidth().background(Ui.colors.inset.copy(alpha = 0.45f)).clickable(onClickLabel = "Подставить") {
                    form.note = note
                    onDone()
                }.heightIn(min = 46.dp).padding(horizontal = 16.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) { Text(note, style = Ui.body, color = Ui.colors.text, maxLines = 1, overflow = TextOverflow.Ellipsis) }
        }
    }
}

@Composable
private fun SumRow(title: String, state: Calculator, onChange: (Calculator) -> Unit, currency: String, active: Boolean, onClick: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().background(if (active) Ui.colors.inset.copy(alpha = 0.5f) else Color.Transparent).clickable(onClickLabel = "Ввести сумму", onClick = onClick)
            .heightIn(min = 68.dp).padding(horizontal = 16.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(title, style = Ui.medium, color = Ui.colors.soft)
        CalculatorValue(state, currency, { onChange(it); if (!active) onClick() }, Modifier.weight(1f).padding(start = 12.dp), active)
    }
}

@Composable
private fun AccountSquare(title: String, account: Account?, modifier: Modifier, onClick: () -> Unit) {
    val data = ledger
    Column(
        modifier.aspectRatio(1f).clip(CardShape).background(Ui.colors.card).border(1.dp, Ui.colors.line, CardShape).clickable(onClick = onClick).padding(10.dp),
        horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center,
    ) {
        Text(title, style = Ui.small, color = Ui.colors.soft)
        if (account == null) {
            Icon(painterResource(R.drawable.ic_wallet), null, Modifier.padding(vertical = 10.dp).size(34.dp), tint = Ui.colors.accent)
            Text("Счёт", style = Ui.strong, color = Ui.colors.text)
        } else {
            Badge(account.icon, account.color, 52.dp, Modifier.padding(vertical = 6.dp))
            Text(account.name, style = Ui.strong, color = Ui.colors.text, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(money(data.states.getValue(account.id).shown, account.currency), style = Ui.small, color = Ui.colors.soft, maxLines = 1)
        }
    }
}

@Composable
fun CategorySheet(categories: List<Category>, chosen: Long?, onChoose: (Category) -> Unit, onClose: () -> Unit) {
    Sheet("Категория", onClose) {
        CategoryGrid(categories, Modifier.weight(1f, fill = false), chosen = chosen) { onChoose(it); onClose() }
    }
}
