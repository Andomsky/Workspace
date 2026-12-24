package app.exchequer.ui.settings

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import app.exchequer.data.IconStyle
import app.exchequer.data.Keys
import app.exchequer.data.ThemeMode
import app.exchequer.domain.Billing
import app.exchequer.domain.NBSP
import app.exchequer.domain.NumberStyle
import app.exchequer.ui.Dates
import app.exchequer.ui.Ui
import app.exchequer.ui.actions
import app.exchequer.ui.ledger
import app.exchequer.ui.nav
import app.exchequer.ui.parts.BackBar
import app.exchequer.ui.parts.Badge
import app.exchequer.ui.parts.BottomArea
import app.exchequer.ui.parts.CardShape
import app.exchequer.ui.parts.ChoiceRow
import app.exchequer.ui.parts.Divider
import app.exchequer.ui.parts.MainButton
import app.exchequer.ui.parts.Page
import app.exchequer.ui.parts.Panel
import app.exchequer.ui.parts.SectionTitle
import app.exchequer.ui.parts.Segments

/** Каким числом начинается расчётный период. */
@Composable
fun BillingDayScreen() {
    val data = ledger
    val nav = nav
    val actions = actions
    var day by rememberSaveable { mutableIntStateOf(data.prefs.billingDay) }
    val billing = Billing(day)
    Page(
        bar = { BackBar("Расчётный период", nav::back) },
        bottom = {
            BottomArea {
                MainButton("Сохранить", {
                    actions.set(Keys.BILLING_DAY, day)
                    nav.back()
                }, enabled = day != data.prefs.billingDay)
            }
        },
    ) {
        Column(Modifier.verticalScroll(rememberScrollState()).padding(horizontal = 16.dp)) {
            Panel(padding = PaddingValues(16.dp)) {
                Text("Сейчас идёт период", style = Ui.small, color = Ui.colors.soft)
                Text(Dates.rangeFull(billing.containing(data.today)), style = Ui.figure, color = Ui.colors.text)
                Text("Следующий: ${Dates.rangeFull(billing.shifted(data.today, 1))}", style = Ui.small, color = Ui.colors.soft)
            }
            SectionTitle("Первый день периода")
            Panel(padding = PaddingValues(8.dp)) {
                for (week in (1..31).chunked(7)) {
                    Row(Modifier.fillMaxWidth()) {
                        for (i in 0 until 7) {
                            val number = week.getOrNull(i)
                            val on = number == day
                            Box(
                                Modifier.weight(1f).aspectRatio(1f).padding(3.dp).clip(CircleShape).background(if (on) Ui.colors.accent else Color.Transparent)
                                    .then(if (number != null) Modifier.clickable { day = number }.semantics { selected = on } else Modifier),
                                contentAlignment = Alignment.Center,
                            ) { if (number != null) Text(number.toString(), style = if (on) Ui.strong else Ui.medium, color = if (on) Ui.colors.onAccent else Ui.colors.text) }
                        }
                    }
                }
            }
            val hint = buildString {
                if (day > 28) append("Если в месяце нет $day-го числа, период начнётся в его последний день. ")
                append("Операции не изменятся, пересчитаются только границы периодов. Месячные бюджеты тоже начнут обновляться $day-го числа.")
            }
            Text(hint, style = Ui.small, color = Ui.colors.soft, modifier = Modifier.padding(16.dp))
        }
    }
}

/** Формат чисел: применяется сразу ко всем суммам. */
@Composable
fun NumbersScreen() {
    val data = ledger
    val nav = nav
    val actions = actions
    Page({ BackBar("Формат", nav::back) }) {
        Column(Modifier.verticalScroll(rememberScrollState()).padding(horizontal = 16.dp)) {
            Panel {
                NumberStyle.entries.forEachIndexed { i, style ->
                    if (i > 0) Divider()
                    ChoiceRow(style.format(1_234_567_89), null, style == data.prefs.numberStyle) { actions.set(Keys.NUMBER_STYLE, style.name) }
                }
            }
            Text(
                "Копейки показываются, только если они есть: 10${NBSP}000$NBSP₽, но 99,90$NBSP₽. В форматах без копеек сумма округляется на экране, а хранится точно.",
                style = Ui.small, color = Ui.colors.soft, modifier = Modifier.padding(16.dp),
            )
        }
    }
}

/** Тема и стиль значков категорий. */
@Composable
fun AppearanceScreen() {
    val data = ledger
    val nav = nav
    val actions = actions
    Page({ BackBar("Оформление", nav::back) }) {
        Column(Modifier.verticalScroll(rememberScrollState()).padding(horizontal = 16.dp)) {
            SectionTitle("Тема")
            Segments(
                listOf(ThemeMode.SYSTEM to "Как в телефоне", ThemeMode.LIGHT to "Светлая", ThemeMode.DARK to "Тёмная"),
                data.prefs.theme, { actions.set(Keys.THEME, it.name) }, Modifier.fillMaxWidth(),
            )
            SectionTitle("Значки категорий")
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                for ((style, title) in listOf(IconStyle.RING to "Кольцо", IconStyle.TINTED to "Цветная иконка")) {
                    val on = data.prefs.iconStyle == style
                    Column(
                        Modifier.weight(1f).clip(CardShape).background(Ui.colors.card).border(if (on) 2.dp else 1.dp, if (on) Ui.colors.accent else Ui.colors.line, CardShape)
                            .clickable { actions.set(Keys.ICON_STYLE, style.name) }.semantics { selected = on }.padding(14.dp),
                        horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        for (pair in listOf("food" to "cafe", "transport" to "clothes")) {
                            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                                for (key in listOf(pair.first, pair.second)) {
                                    val sample = app.exchequer.data.Standard.categories.first { it.key == key }
                                    Badge(sample.icon, sample.color, 58.dp, style = style)
                                }
                            }
                        }
                        Text(title, style = if (on) Ui.strong else Ui.medium, color = Ui.colors.text, textAlign = TextAlign.Center)
                    }
                }
            }
        }
    }
}
