package app.exchequer.ui.parts

import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.exchequer.R
import app.exchequer.domain.Calculator
import app.exchequer.ui.Ui
import app.exchequer.ui.ledger
import app.exchequer.ui.money
import kotlinx.coroutines.delay
import kotlin.math.abs

private val KEYS = listOf("123+", "456−", "789×", ",0⌫÷")

/** Клавиши калькулятора. Кнопки «=» нет: результат считается сразу. */
@Composable
fun CalculatorPad(state: Calculator, onChange: (Calculator) -> Unit, modifier: Modifier = Modifier, keyHeight: Dp = 52.dp) {
    val point = ledger.prefs.numberStyle.inputPoint
    Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        for (row in KEYS) {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                for (key in row) {
                    Key(key, point, Modifier.weight(1f).height(keyHeight), { onChange(state.press(key)) }, { if (key == Calculator.BACK) onChange(Calculator()) })
                }
            }
        }
    }
}

@Composable
private fun Key(key: Char, point: Char, modifier: Modifier, onClick: () -> Unit, onLong: () -> Unit) {
    val haptic = LocalHapticFeedback.current
    val operator = key in Calculator.OPERATORS
    val label = when (key) {
        '+' -> "Плюс"
        '−' -> "Минус"
        '×' -> "Умножить"
        '÷' -> "Разделить"
        ',' -> "Запятая"
        Calculator.BACK -> "Стереть, долгое нажатие стирает всё"
        else -> key.toString()
    }
    Box(
        modifier.clip(RoundedCornerShape(14.dp)).background(if (operator) Ui.colors.accentSoft else Ui.colors.card)
            .combinedClickable(
                role = Role.Button,
                onLongClick = if (key == Calculator.BACK) onLong else null,
                onClick = {
                    haptic.performHapticFeedback(HapticFeedbackType.KeyboardTap)
                    onClick()
                },
            ).semantics { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) {
        if (key == Calculator.BACK) {
            Icon(painterResource(R.drawable.ic_backspace), null, Modifier.size(24.dp), tint = Ui.colors.text)
        } else {
            Text((if (key == ',') point else key).toString(), style = Ui.figure, color = if (operator) Ui.colors.accent else Ui.colors.text)
        }
    }
}

/**
 * Крупная сумма, а если в выражении есть действия, то и само выражение над ней. Курсор ставят нажатием на цифры
 * и ведут по ним пальцем, тогда вызывается [onChange]. null: эту сумму не меняют. [active]: калькулятор вводит именно сюда.
 */
@Composable
fun CalculatorValue(
    state: Calculator,
    currency: String,
    onChange: ((Calculator) -> Unit)?,
    modifier: Modifier = Modifier,
    active: Boolean = true,
    align: TextAlign = TextAlign.End,
) {
    val style = ledger.prefs.numberStyle
    val shown = remember(state.text, style) { state.shown(style) }
    val value = state.value
    val big = Ui.hero.copy(fontSize = 28.sp, textAlign = align)
    val ink = if ((value ?: 0) == 0L) Ui.colors.soft else Ui.colors.text
    Column(modifier) {
        if (state.hasOperation) {
            CursorText(shown.text, shown.stops, state, active, onChange, Ui.figure.copy(fontSize = 20.sp, lineHeight = 26.sp, fontWeight = FontWeight.Medium, textAlign = align), Ui.colors.text, 13.sp, lines = 4)
            FitText(if (value == null) "—" else money(value, currency), big, Modifier.fillMaxWidth(), color = ink)
        } else {
            val empty = state.text.isEmpty()
            CursorText((if (empty) "0" else shown.text) + money(0, currency).drop(1), if (empty) intArrayOf(1) else shown.stops, state, active, onChange, big, ink, 10.sp, lines = 1)
        }
    }
}

/** Строка с курсором. [stops]: места в [text], куда он может встать, по одному на каждый знак выражения и последнее в конце. */
@Composable
private fun CursorText(text: String, stops: IntArray, state: Calculator, active: Boolean, onChange: ((Calculator) -> Unit)?, style: TextStyle, color: Color, min: TextUnit, lines: Int) {
    val haptic = LocalHapticFeedback.current
    val accent = Ui.colors.accent
    var layout by remember { mutableStateOf<TextLayoutResult?>(null) }
    var lit by remember { mutableStateOf(true) }
    var touches by remember { mutableIntStateOf(0) }
    var drop by remember { mutableStateOf(false) }
    // Черта мигает, а после каждого сдвига сначала горит. Капелька видна, пока курсор двигают, и немного потом.
    LaunchedEffect(state, active) {
        lit = true
        while (active) {
            delay(530)
            lit = !lit
        }
    }
    LaunchedEffect(touches) {
        if (touches == 0) return@LaunchedEffect
        drop = true
        delay(2_500)
        drop = false
    }
    val now by rememberUpdatedState(state)
    val places by rememberUpdatedState(stops)
    val change by rememberUpdatedState(onChange)

    fun place(i: Int, drawn: TextLayoutResult): Rect = drawn.getCursorRect(places[i].coerceAtMost(drawn.layoutInput.text.length))

    /** Ближайшее место: сначала строка под пальцем, потом расстояние по ней. */
    fun nearest(at: Offset): Int {
        val drawn = layout ?: return now.cursor
        return places.indices.minBy { i ->
            val spot = place(i, drawn)
            val off = maxOf(spot.top - at.y, at.y - spot.bottom, 0f)
            off * 1_000 + abs(spot.center.x - at.x)
        }
    }

    fun move(to: Int) {
        touches++
        if (to != now.cursor) haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
        change?.invoke(now.at(to))
    }

    val gestures = if (onChange == null) Modifier else Modifier.pointerInput(Unit) {
        val margin = 24.dp.toPx()
        detectTapGestures { at ->
            val drawn = layout
            // Нажали на пустое место сбоку от суммы: хотят продолжить ввод, а не начать с первой цифры.
            val aside = drawn != null && drawn.getLineForVerticalPosition(at.y).let { at.x < drawn.getLineLeft(it) - margin }
            move(if (aside) places.lastIndex else nearest(at))
        }
    }.pointerInput(Unit) {
        detectHorizontalDragGestures(onDragStart = { move(nearest(it)) }) { touch, _ ->
            touch.consume()
            move(nearest(touch.position))
        }
    }.semantics {
        customActions = listOf(
            CustomAccessibilityAction("Курсор левее") { move((now.cursor - 1).coerceAtLeast(0)); true },
            CustomAccessibilityAction("Курсор правее") { move((now.cursor + 1).coerceAtMost(places.lastIndex)); true },
        )
    }
    BasicText(
        text,
        Modifier.fillMaxWidth().then(gestures).drawWithContent {
            drawContent()
            val drawn = layout
            // Раскладка может на кадр отстать от текста: тогда места курсора ещё не её.
            if (onChange == null || !active || drawn == null || drawn.layoutInput.text.text != text) return@drawWithContent
            val spot = place(state.cursor.coerceIn(places.indices), drawn)
            if (lit || drop) drawLine(accent, spot.topCenter, spot.bottomCenter, 2.dp.toPx())
            if (drop) {
                val r = 6.dp.toPx()
                val center = spot.bottomCenter + Offset(0f, r * 1.5f)
                drawCircle(accent, r, center)
                drawPath(
                    Path().apply {
                        moveTo(spot.center.x, spot.bottom)
                        lineTo(center.x - r * 0.75f, center.y - r * 0.66f)
                        lineTo(center.x + r * 0.75f, center.y - r * 0.66f)
                        close()
                    },
                    accent,
                )
            }
        },
        style = style.copy(color = color), onTextLayout = { layout = it }, maxLines = lines, softWrap = lines > 1,
        autoSize = TextAutoSize.StepBased(minFontSize = min, maxFontSize = style.fontSize, stepSize = 0.5.sp),
    )
}

/** Чтобы выражение и курсор пережили поворот экрана. */
val CalculatorSaver: Saver<Calculator, Any> = listSaver(save = { listOf(it.text, it.cursor) }, restore = { Calculator(it[0] as String, it[1] as Int) })

/** Ввод суммы в отдельной панели: лимит бюджета, баланс счёта, кредитный лимит. */
@Composable
fun AmountSheet(title: String, initial: Long, currency: String, onDone: (Long) -> Unit, onClose: () -> Unit, allowNegative: Boolean = false, hint: String? = null) {
    var state by rememberSaveable(stateSaver = CalculatorSaver) { mutableStateOf(Calculator.of(initial)) }
    val value = state.value ?: 0
    Sheet(title, onClose) {
        if (hint != null) Text(hint, style = Ui.small, color = Ui.colors.soft, modifier = Modifier.padding(start = 4.dp, bottom = 8.dp))
        CalculatorValue(state, currency, { state = it }, Modifier.padding(horizontal = 8.dp).padding(bottom = 16.dp))
        CalculatorPad(state, { state = it })
        MainButton(
            "Готово", { onDone(value); onClose() }, Modifier.padding(top = 12.dp).navigationBarsPadding(),
            enabled = allowNegative || value >= 0,
        )
    }
}
