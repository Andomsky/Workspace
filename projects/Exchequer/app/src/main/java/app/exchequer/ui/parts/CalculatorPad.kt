package app.exchequer.ui.parts

import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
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
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.exchequer.R
import app.exchequer.domain.Calculator
import app.exchequer.ui.Ui
import app.exchequer.ui.ledger
import app.exchequer.ui.money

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

/** Крупная сумма, а над ней само выражение, если в нём есть действия. */
@Composable
fun CalculatorValue(state: Calculator, currency: String, modifier: Modifier = Modifier, align: TextAlign = TextAlign.End) {
    val style = ledger.prefs.numberStyle
    Column(modifier) {
        if (state.hasOperation) {
            Text(
                state.display(style), style = Ui.small, color = Ui.colors.soft, textAlign = align, maxLines = 1,
                overflow = TextOverflow.StartEllipsis, modifier = Modifier.fillMaxWidth(),
            )
        }
        val value = state.value
        val text = when {
            state.hasOperation && value == null -> "—"
            state.hasOperation -> money(value ?: 0, currency)
            else -> state.display(style).ifEmpty { "0" } + money(0, currency).drop(1)
        }
        Text(
            text, color = if ((value ?: 0) == 0L) Ui.colors.soft else Ui.colors.text, textAlign = align, maxLines = 1,
            style = Ui.hero.copy(fontSize = if (text.length > 14) 22.sp else 28.sp), modifier = Modifier.fillMaxWidth(),
        )
    }
}

/** Ввод суммы в отдельной панели: лимит бюджета, баланс счёта, кредитный лимит. */
@Composable
fun AmountSheet(title: String, initial: Long, currency: String, onDone: (Long) -> Unit, onClose: () -> Unit, allowNegative: Boolean = false, hint: String? = null) {
    var text by rememberSaveable { mutableStateOf(Calculator.of(initial).text) }
    val state = Calculator(text)
    val value = state.value ?: 0
    Sheet(title, onClose) {
        if (hint != null) Text(hint, style = Ui.small, color = Ui.colors.soft, modifier = Modifier.padding(start = 4.dp, bottom = 8.dp))
        CalculatorValue(state, currency, Modifier.padding(horizontal = 8.dp).padding(bottom = 12.dp))
        CalculatorPad(state, { text = it.text })
        MainButton(
            "Готово", { onDone(value); onClose() }, Modifier.padding(top = 12.dp).navigationBarsPadding(),
            enabled = allowNegative || value >= 0,
        )
    }
}
