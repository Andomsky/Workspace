package app.exchequer.ui.parts

import androidx.annotation.DrawableRes
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.DatePicker
import androidx.compose.material3.DatePickerDefaults
import androidx.compose.material3.DatePickerDialog
import androidx.compose.material3.DatePickerState
import androidx.compose.material3.DisplayMode
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.SelectableDates
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import app.exchequer.R
import app.exchequer.data.Account
import app.exchequer.ui.Dates
import app.exchequer.ui.Ui
import app.exchequer.ui.ledger
import app.exchequer.ui.money
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneOffset

/** Вопрос с крестиком и галочкой. [no] = null: сообщение с одной кнопкой. [choice]: оба ответа равноправны, крестик выглядел бы отменой. */
@Composable
fun AskDialog(
    title: String,
    text: String,
    yes: String,
    onYes: () -> Unit,
    onNo: () -> Unit,
    no: String? = "Отмена",
    onDismiss: () -> Unit = onNo,
    danger: Boolean = false,
    choice: Boolean = false,
    extra: (@Composable ColumnScope.() -> Unit)? = null,
) {
    Dialog(onDismissRequest = onDismiss) {
        Column(
            Modifier.fillMaxWidth().clip(RoundedCornerShape(26.dp)).background(Ui.colors.card).padding(20.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text(title, style = Ui.title, color = Ui.colors.text)
            Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                if (text.isNotEmpty()) Text(text, style = Ui.body, color = Ui.colors.soft)
                extra?.invoke(this)
            }
            Row(Modifier.fillMaxWidth().padding(top = 4.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                if (no != null) DialogButton(no, R.drawable.ic_close.takeIf { !choice }, Ui.colors.inset, Ui.colors.text, onNo, Modifier.weight(1f))
                DialogButton(yes, R.drawable.ic_check.takeIf { !choice }, if (danger) Ui.colors.expense else Ui.colors.accent, Ui.colors.onAccent, onYes, Modifier.weight(1f))
            }
        }
    }
}

@Composable
private fun DialogButton(text: String, @DrawableRes icon: Int?, back: Color, ink: Color, onClick: () -> Unit, modifier: Modifier) {
    Row(
        modifier.heightIn(min = 48.dp).clip(FieldShape).background(back).clickable(onClick = onClick).padding(horizontal = 10.dp, vertical = 8.dp),
        horizontalArrangement = Arrangement.Center, verticalAlignment = Alignment.CenterVertically,
    ) {
        if (icon != null) {
            Icon(painterResource(icon), null, Modifier.size(18.dp), tint = ink)
            Spacer(Modifier.width(6.dp))
        }
        FitText(text, Ui.strong, color = ink)
    }
}

/** Выдвижная панель со списком. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun Sheet(title: String, onClose: () -> Unit, content: @Composable ColumnScope.() -> Unit) {
    CoversScreen()
    ModalBottomSheet(
        onDismissRequest = onClose, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
        containerColor = Ui.colors.background, contentColor = Ui.colors.text,
    ) {
        Column(Modifier.fillMaxWidth().navigationBarsPadding().padding(horizontal = 16.dp).padding(bottom = 12.dp)) {
            Text(title, style = Ui.title, color = Ui.colors.text, modifier = Modifier.padding(start = 4.dp, bottom = 12.dp))
            content()
        }
    }
}

/** Список, из которого выбирают одно значение. */
@Composable
fun <T> ChoiceSheet(
    title: String,
    options: List<T>,
    chosen: T?,
    label: (T) -> String,
    onChoose: (T) -> Unit,
    onClose: () -> Unit,
    hint: (T) -> String? = { null },
    lead: (@Composable (T) -> Unit)? = null,
) {
    Sheet(title, onClose) {
        Panel(Modifier.weight(1f, fill = false)) {
            Column(Modifier.verticalScroll(rememberScrollState())) {
                options.forEachIndexed { i, option ->
                    if (i > 0) Divider()
                    ChoiceRow(label(option), hint(option), option == chosen, lead?.let { { it(option) } }) { onChoose(option); onClose() }
                }
            }
        }
    }
}

@Composable
fun ChoiceRow(text: String, hint: String?, chosen: Boolean, lead: (@Composable () -> Unit)? = null, onClick: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().clickable(onClick = onClick).heightIn(min = 56.dp).padding(horizontal = 16.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (lead != null) {
            lead()
            Spacer(Modifier.width(12.dp))
        }
        Column(Modifier.weight(1f)) {
            Text(text, style = if (chosen) Ui.strong else Ui.medium, color = Ui.colors.text)
            if (hint != null) Text(hint, style = Ui.small, color = Ui.colors.soft)
        }
        if (chosen) Icon(painterResource(R.drawable.ic_check), "Выбрано", Modifier.size(20.dp), tint = Ui.colors.accent)
    }
}

@Composable
fun AccountSheet(title: String, accounts: List<Account>, chosen: Long?, onChoose: (Account) -> Unit, onClose: () -> Unit, onCreate: (() -> Unit)? = null) {
    val data = ledger
    Sheet(title, onClose) {
        if (accounts.isEmpty()) {
            Empty("Подходящих счетов нет", if (onCreate == null) "Создайте счёт на экране «Счета»." else "Создайте счёт, он сразу появится в этом списке.")
        } else {
            Panel(Modifier.weight(1f, fill = false)) {
                Column(Modifier.verticalScroll(rememberScrollState())) {
                    accounts.forEachIndexed { i, account ->
                        if (i > 0) Divider()
                        ChoiceRow(
                            account.name, money(data.states.getValue(account.id).shown, account.currency), account.id == chosen,
                            lead = { Badge(account.icon, account.color, 40.dp) },
                        ) { onChoose(account); onClose() }
                    }
                }
            }
        }
        if (onCreate != null) SoftButton("Добавить счёт", { onClose(); onCreate() }, Modifier.fillMaxWidth().padding(top = 12.dp), R.drawable.ic_plus)
    }
}

/** Календарь с кнопками «Выбрать» и «Отмена». Карандаш в углу переключает на ввод даты с клавиатуры. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun DateDialog(date: LocalDate, onPick: (LocalDate) -> Unit, onClose: () -> Unit, min: LocalDate? = null, max: LocalDate? = null) {
    val state = remember {
        DatePickerState(
            locale = Dates.ru,
            initialSelectedDateMillis = date.millis(),
            yearRange = 2000..2100,
            initialDisplayMode = DisplayMode.Picker,
            selectableDates = object : SelectableDates {
                override fun isSelectableDate(utcTimeMillis: Long): Boolean {
                    val day = utcTimeMillis.date()
                    return (min == null || day >= min) && (max == null || day <= max)
                }

                override fun isSelectableYear(year: Int) = (min == null || year >= min.year) && (max == null || year <= max.year)
            },
        )
    }
    val chosen = state.selectedDateMillis?.date()
    DatePickerDialog(
        onDismissRequest = onClose,
        confirmButton = { TextAction("Выбрать", { onPick(chosen!!); onClose() }, enabled = chosen != null) },
        dismissButton = { TextAction("Отмена", onClose, color = Ui.colors.soft) },
        colors = DatePickerDefaults.colors(containerColor = Ui.colors.card),
    ) {
        DatePicker(state, colors = DatePickerDefaults.colors(containerColor = Ui.colors.card))
    }
}

private fun LocalDate.millis(): Long = atStartOfDay(ZoneOffset.UTC).toInstant().toEpochMilli()
private fun Long.date(): LocalDate = Instant.ofEpochMilli(this).atZone(ZoneOffset.UTC).toLocalDate()

/** Круглая подложка под значок в списках настроек. */
@Composable
fun IconDisc(@DrawableRes icon: Int, modifier: Modifier = Modifier) {
    Box(modifier.size(40.dp).clip(RoundedCornerShape(13.dp)).background(Ui.colors.accentSoft), contentAlignment = Alignment.Center) {
        Icon(painterResource(icon), null, Modifier.size(20.dp), tint = Ui.colors.accent)
    }
}
