package app.exchequer.ui.finance

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import app.exchequer.R
import app.exchequer.domain.DaySum
import app.exchequer.domain.NEWEST_FIRST
import app.exchequer.domain.byDay
import app.exchequer.domain.compact
import app.exchequer.ui.Dates
import app.exchequer.ui.Ui
import app.exchequer.ui.ledger
import app.exchequer.ui.money
import app.exchequer.ui.nav
import app.exchequer.ui.parts.BackBar
import app.exchequer.ui.parts.Divider
import app.exchequer.ui.parts.Empty
import app.exchequer.ui.parts.IconAction
import app.exchequer.ui.parts.Page
import app.exchequer.ui.parts.Panel
import java.time.LocalDate
import java.time.YearMonth

private val WEEK = listOf("пн", "вт", "ср", "чт", "пт", "сб", "вс")

/** Календарь: под каждым днём сколько списано и начислено. */
@Composable
fun CalendarScreen() {
    val data = ledger
    val nav = nav
    var monthText by rememberSaveable { mutableStateOf(YearMonth.from(data.today).toString()) }
    var dayNumber by rememberSaveable { mutableLongStateOf(data.today.toEpochDay()) }
    val month = YearMonth.parse(monthText)
    val chosen = LocalDate.ofEpochDay(dayNumber)
    val currency = data.currency
    val days = remember(data, currency) { byDay(data.operations.filter { data.currencyOf(it) == currency }, data::isExpense) }
    Page({ BackBar("Календарь", nav::back) }) {
        LazyColumn(contentPadding = PaddingValues(start = 12.dp, end = 12.dp, bottom = 32.dp)) {
            item {
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.Center) {
                    IconAction(R.drawable.ic_left, "Предыдущий месяц", { monthText = month.minusMonths(1).toString() })
                    Text(Dates.month(month.atDay(1)), style = Ui.strong, color = Ui.colors.text, textAlign = TextAlign.Center, modifier = Modifier.weight(1f))
                    IconAction(R.drawable.ic_right, "Следующий месяц", { monthText = month.plusMonths(1).toString() }, enabled = month < YearMonth.from(data.today))
                }
                Row(Modifier.fillMaxWidth().padding(vertical = 6.dp)) {
                    for (name in WEEK) Text(name, style = Ui.tiny, color = Ui.colors.soft, textAlign = TextAlign.Center, modifier = Modifier.weight(1f))
                }
                val blanks = month.atDay(1).dayOfWeek.value - 1
                val cells = List<LocalDate?>(blanks) { null } + (1..month.lengthOfMonth()).map(month::atDay)
                for (week in cells.chunked(7)) {
                    Row(Modifier.fillMaxWidth()) {
                        for (i in 0 until 7) {
                            Box(Modifier.weight(1f).padding(2.dp)) {
                                week.getOrNull(i)?.let { date -> DayCell(date, days[date], date == chosen, date == data.today, date > data.today) { dayNumber = date.toEpochDay() } }
                            }
                        }
                    }
                }
                val sum = days[chosen]
                Row(Modifier.fillMaxWidth().padding(start = 6.dp, end = 6.dp, top = 18.dp, bottom = 10.dp), verticalAlignment = Alignment.CenterVertically) {
                    Text(Dates.day(chosen, data.today), style = Ui.title, color = Ui.colors.text, modifier = Modifier.weight(1f))
                    if (sum != null && sum.spent > 0) Text(money(-sum.spent, currency), style = Ui.strong, color = Ui.colors.expense)
                    if (sum != null && sum.earned > 0) Text("  " + money(sum.earned, currency, plus = true), style = Ui.strong, color = Ui.colors.income)
                }
            }
            val list = data.operations.filter { it.date == chosen && data.currencyOf(it) == currency }.sortedWith(NEWEST_FIRST)
            item {
                Panel {
                    if (list.isEmpty()) Empty("В этот день операций нет", "Выберите другой день: под датами видны списания и начисления.")
                    list.forEachIndexed { i, operation ->
                        if (i > 0) Divider(66.dp)
                        OperationRow(operation, mixed = true)
                    }
                }
            }
        }
    }
}

@Composable
private fun DayCell(date: LocalDate, sum: DaySum?, chosen: Boolean, today: Boolean, future: Boolean, onClick: () -> Unit) {
    val shape = RoundedCornerShape(12.dp)
    val point = ledger.prefs.numberStyle.inputPoint
    Column(
        Modifier.fillMaxWidth().height(58.dp).clip(shape).background(if (chosen) Ui.colors.accentSoft else Color.Transparent)
            .then(if (today) Modifier.border(1.5.dp, Ui.colors.accent, shape) else Modifier)
            .clickable(enabled = !future, onClick = onClick).padding(top = 6.dp).semantics { contentDescription = Dates.day(date) },
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(date.dayOfMonth.toString(), style = if (chosen || today) Ui.strong else Ui.medium, color = if (future) Ui.colors.soft.copy(alpha = 0.5f) else Ui.colors.text)
        if (sum != null && sum.spent > 0) Text("−" + compact(sum.spent, point), style = Ui.tiny, color = Ui.colors.expense, maxLines = 1)
        if (sum != null && sum.earned > 0) Text("+" + compact(sum.earned, point), style = Ui.tiny, color = Ui.colors.income, maxLines = 1)
    }
}
