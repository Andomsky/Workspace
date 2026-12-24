package app.exchequer.ui.operation

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import app.exchequer.data.Repeat
import app.exchequer.ui.Dates
import app.exchequer.ui.Ui
import app.exchequer.ui.ledger
import app.exchequer.ui.parts.ChoiceRow
import app.exchequer.ui.parts.DateDialog
import app.exchequer.ui.parts.Divider
import app.exchequer.ui.parts.FieldRow
import app.exchequer.ui.parts.MainButton
import app.exchequer.ui.parts.Panel
import app.exchequer.ui.parts.Sheet
import app.exchequer.ui.parts.SwitchRow

/** Повтор операции: период, для своего периода число дней и начало, по желанию дата окончания. */
@Composable
fun RepeatSheet(form: OperationForm, onClose: () -> Unit) {
    val today = ledger.today
    var pickStart by remember { mutableStateOf(false) }
    var pickEnd by remember { mutableStateOf(false) }
    Sheet("Повтор", onClose) {
        Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState())) {
            Panel {
                Repeat.entries.forEachIndexed { i, repeat ->
                    if (i > 0) Divider()
                    ChoiceRow(if (repeat == Repeat.CUSTOM) "Свой период" else repeat.text(0), null, form.repeat == repeat) {
                        form.repeat = repeat
                        if (repeat == Repeat.NEVER) form.endDate = null
                    }
                }
            }
            if (form.repeat != Repeat.NEVER) {
                Panel(Modifier.padding(top = 12.dp)) {
                    if (form.repeat == Repeat.CUSTOM) {
                        DaysRow("Повторять через, дней", form.customDays) { form.customDays = it }
                        Divider()
                        FieldRow("Дата начала", value = Dates.relative(form.date, today), onClick = { pickStart = true })
                        Divider()
                    }
                    SwitchRow("Закончить в определённый день", form.endDate != null, { on -> if (on) pickEnd = true else form.endDate = null })
                    form.endDate?.let {
                        Divider()
                        FieldRow("Последний день", value = Dates.full(it), onClick = { pickEnd = true })
                    }
                }
            }
        }
        MainButton("Готово", onClose, Modifier.padding(top = 12.dp))
    }
    if (pickStart) DateDialog(form.date, { form.date = it }, { pickStart = false })
    if (pickEnd) DateDialog(form.endDate ?: form.date.plusMonths(12), { form.endDate = it }, { pickEnd = false }, min = form.date)
}

/** Число дней, которое вводится прямо в строке. */
@Composable
fun DaysRow(title: String, days: Int, onChange: (Int) -> Unit) {
    var text by remember { mutableStateOf(days.toString()) }
    Row(Modifier.fillMaxWidth().heightIn(min = 60.dp).padding(horizontal = 16.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(title, style = Ui.medium, color = Ui.colors.text, modifier = Modifier.weight(1f))
        BasicTextField(
            text,
            { value ->
                text = value.filter(Char::isDigit).take(4)
                text.toIntOrNull()?.takeIf { it > 0 }?.let(onChange)
            },
            Modifier.width(80.dp).semantics { contentDescription = title }, singleLine = true,
            textStyle = Ui.figure.copy(color = Ui.colors.text, textAlign = TextAlign.End), cursorBrush = SolidColor(Ui.colors.accent),
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
        )
    }
}
