package app.exchequer.ui.settings

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.core.content.res.ResourcesCompat
import androidx.core.graphics.drawable.toBitmap
import app.exchequer.R
import app.exchequer.data.ColorTheme
import app.exchequer.data.IconMetal
import app.exchequer.data.IconStyle
import app.exchequer.data.Keys
import app.exchequer.data.Standard
import app.exchequer.data.ThemeMode
import app.exchequer.domain.Billing
import app.exchequer.domain.NBSP
import app.exchequer.domain.NumberStyle
import app.exchequer.system.LauncherIcon
import app.exchequer.ui.Dates
import app.exchequer.ui.Ui
import app.exchequer.ui.WithPalette
import app.exchequer.ui.actions
import app.exchequer.ui.isDark
import app.exchequer.ui.ledger
import app.exchequer.ui.nav
import app.exchequer.ui.palette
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
import app.exchequer.ui.parts.SwitchRow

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

/** Цвета, светлая или тёмная половина и вид иконок. Всё применяется сразу. */
@Composable
fun AppearanceScreen() {
    val data = ledger
    val nav = nav
    val actions = actions
    val prefs = data.prefs
    Page({ BackBar("Оформление", nav::back) }) {
        Column(Modifier.verticalScroll(rememberScrollState()).padding(horizontal = 16.dp)) {
            SectionTitle("Цвет иконок", Modifier.padding(top = 0.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                for (metal in IconMetal.entries) {
                    val on = prefs.iconMetal == metal && prefs.iconStyle == IconStyle.RING
                    Column(
                        Modifier.weight(1f).clip(CardShape).background(Ui.colors.card).border(if (on) 2.dp else 1.dp, if (on) Ui.colors.accent else Ui.colors.line, CardShape)
                            .clickable {
                                // Металл виден только в кольцах: в «Цветной иконке» рисунок берёт цвет категории.
                                actions.act {
                                    set(Keys.ICON_METAL, metal.name)
                                    set(Keys.ICON_STYLE, IconStyle.RING.name)
                                }
                            }.semantics { selected = on }.padding(vertical = 12.dp),
                        horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) { for (key in listOf("food", "cafe")) SampleBadge(key, 40.dp, IconStyle.RING, metal) }
                        Text(metal.title, style = if (on) Ui.strong else Ui.medium, color = Ui.colors.text)
                    }
                }
            }
            SectionTitle("Тема")
            for (pair in ColorTheme.entries.chunked(2)) {
                Row(Modifier.padding(bottom = 12.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    for (theme in pair) ThemeSample(theme, theme == prefs.colorTheme, Modifier.weight(1f)) { actions.set(Keys.COLOR_THEME, theme.name) }
                    if (pair.size == 1) Spacer(Modifier.weight(1f))
                }
            }
            if (LauncherIcon.works) {
                Panel(Modifier.padding(bottom = 12.dp)) {
                    SwitchRow(
                        "Значок в цвет темы", prefs.iconByTheme, { actions.set(Keys.ICON_BY_THEME, it) },
                        hint = "Значок приложения сменится, когда вы из него выйдете",
                        lead = { LauncherSample(LauncherIcon.wanted(prefs), 52.dp) },
                    )
                }
            }
            SectionTitle("Светлая или тёмная", Modifier.padding(top = 0.dp))
            Segments(
                listOf(ThemeMode.SYSTEM to "Как телефон", ThemeMode.LIGHT to "Светлая", ThemeMode.DARK to "Тёмная"),
                prefs.theme, { actions.set(Keys.THEME, it.name) }, Modifier.fillMaxWidth(),
            )
            SectionTitle("Значки категорий")
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                for ((style, title) in listOf(IconStyle.RING to "Кольцо", IconStyle.TINTED to "Цветная иконка")) {
                    val on = prefs.iconStyle == style
                    Column(
                        Modifier.weight(1f).clip(CardShape).background(Ui.colors.card).border(if (on) 2.dp else 1.dp, if (on) Ui.colors.accent else Ui.colors.line, CardShape)
                            .clickable { actions.set(Keys.ICON_STYLE, style.name) }.semantics { selected = on }.padding(14.dp),
                        horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        for (pair in listOf("food" to "cafe", "transport" to "clothes")) {
                            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                                for (key in listOf(pair.first, pair.second)) SampleBadge(key, 58.dp, style)
                            }
                        }
                        Text(title, style = if (on) Ui.strong else Ui.medium, color = Ui.colors.text, textAlign = TextAlign.Center)
                    }
                }
            }
        }
    }
}

@Composable
private fun SampleBadge(key: String, size: Dp, style: IconStyle, metal: IconMetal = ledger.prefs.iconMetal) {
    val sample = Standard.categories.first { it.key == key }
    Badge(sample.icon, sample.color, size, style = style, metal = metal)
}

/** Значок приложения той формы, какую ему придаёт этот телефон. */
@Composable
private fun LauncherSample(theme: ColorTheme, size: Dp) {
    val resources = LocalResources.current
    val side = with(LocalDensity.current) { size.roundToPx() }
    val picture = remember(theme, side, resources) {
        ResourcesCompat.getDrawable(resources, LauncherIcon.picture(theme), null)!!.toBitmap(side, side).asImageBitmap()
    }
    Image(picture, null, Modifier.size(size))
}

/** Кусочек главного экрана в цветах темы. */
@Composable
private fun ThemeSample(theme: ColorTheme, on: Boolean, modifier: Modifier, onClick: () -> Unit) {
    val prefs = ledger.prefs
    val frame = if (on) Ui.colors.accent else Ui.colors.line
    WithPalette(palette(theme, isDark(prefs.theme))) {
        val c = Ui.colors
        Column(
            modifier.clip(CardShape).background(c.background).border(if (on) 3.dp else 1.dp, frame, CardShape)
                .clickable(onClick = onClick).semantics { selected = on }.padding(12.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            for ((key, part) in listOf("food" to 0.72f, "cafe" to 0.4f)) {
                Row(
                    Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).background(c.card).border(1.dp, c.line, RoundedCornerShape(12.dp)).padding(8.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically,
                ) {
                    SampleBadge(key, 30.dp, prefs.iconStyle)
                    Box(Modifier.weight(1f).height(6.dp).clip(CircleShape).background(c.inset)) { Box(Modifier.fillMaxWidth(part).height(6.dp).clip(CircleShape).background(c.income)) }
                }
            }
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(theme.title, style = if (on) Ui.strong else Ui.medium, color = c.text, modifier = Modifier.weight(1f))
                Box(Modifier.size(26.dp).clip(CircleShape).background(c.accent), contentAlignment = Alignment.Center) {
                    Icon(painterResource(if (on) R.drawable.ic_check else R.drawable.ic_plus), null, Modifier.size(15.dp), tint = c.onAccent)
                }
            }
        }
    }
}
