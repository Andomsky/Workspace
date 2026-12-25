package app.exchequer.ui.parts

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.horizontalDrag
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.exchequer.domain.NBSP
import app.exchequer.domain.compact
import app.exchequer.ui.Dates
import app.exchequer.ui.Ui
import app.exchequer.ui.ledger
import app.exchequer.ui.money
import java.time.LocalDate
import kotlin.math.PI
import kotlin.math.atan2
import kotlin.math.hypot
import kotlin.math.roundToInt

/** Часть целого: сектор пирога, кусок столбика или слой пирамидки. */
data class Slice(val name: String, val color: Color, val sum: Long)

fun percent(part: Double): String {
    val value = part * 100
    return if (value > 0 && value < 1) "<1$NBSP%" else "${value.roundToInt()}$NBSP%"
}

/** Пирог с суммой в середине. Нажатие на сектор показывает его название, сумму и долю. */
@Composable
fun Donut(slices: List<Slice>, title: String, currency: String, modifier: Modifier = Modifier) {
    val total = slices.sumOf { it.sum }
    var chosen by remember(slices) { mutableIntStateOf(-1) }
    val appearance = rememberAppearance(slices)
    val rest = Ui.colors.inset
    Box(modifier.size(232.dp).appears(appearance), contentAlignment = Alignment.Center) {
        Canvas(
            Modifier.size(232.dp)
                .semantics { contentDescription = title + ": " + slices.joinToString { it.name } }
                .pointerInput(slices) {
                    detectTapGestures { at ->
                        val dx = at.x - size.width / 2f
                        val dy = at.y - size.height / 2f
                        val r = hypot(dx, dy) / (size.width / 2f)
                        val turn = ((atan2(dy, dx) / (2 * PI) + 1.25) % 1.0) * total
                        var sum = 0L
                        val hit = if (r in 0.5f..1.05f) slices.indexOfFirst { sum += it.sum; turn < sum } else -1
                        chosen = if (hit == chosen) -1 else hit
                    }
                },
        ) {
            val width = size.minDimension * 0.185f
            val lift = size.minDimension * 0.02f
            val radius = size.minDimension / 2 - width / 2 - lift
            val gap = (2.dp.toPx() / radius * 180 / PI).toFloat()
            fun arc(color: Color, start: Float, sweep: Float, w: Float) = drawArc(
                color, start, sweep, useCenter = false, topLeft = Offset(center.x - radius, center.y - radius),
                size = Size(radius * 2, radius * 2), style = Stroke(w),
            )
            val grow = appearance.progress
            if (total <= 0) {
                arc(rest, 0f, 360f, width)
            } else {
                var from = -90f
                slices.forEachIndexed { i, slice ->
                    val sweep = (slice.sum.toDouble() / total * 360 * grow).toFloat()
                    val space = if (slices.size > 1 && sweep > gap * 1.5f) gap else 0f
                    val faded = chosen >= 0 && chosen != i
                    arc(if (faded) slice.color.copy(alpha = 0.35f) else slice.color, from + space / 2, sweep - space, if (chosen == i) width + lift * 2 else width)
                    from += sweep
                }
            }
        }
        val slice = slices.getOrNull(chosen)
        Column(Modifier.width(128.dp), horizontalAlignment = Alignment.CenterHorizontally) {
            Text(slice?.name ?: title, style = Ui.small, color = Ui.colors.soft, textAlign = TextAlign.Center, maxLines = 2, overflow = TextOverflow.Ellipsis)
            FitText(money(slice?.sum ?: total, currency), Ui.figure)
            if (slice != null) Text(percent(slice.sum.toDouble() / total), style = Ui.small, color = Ui.colors.soft)
        }
    }
}

data class DayColumn(val date: LocalDate, val parts: List<Slice>) {
    val sum: Long get() = parts.sumOf { it.sum }
}

/** Столбик на каждый день периода, внутри цвета категорий. Нажатие или ведение пальцем выбирает день. */
@Composable
fun Columns(days: List<DayColumn>, title: String, currency: String, modifier: Modifier = Modifier) {
    val max = days.maxOfOrNull { it.sum } ?: 0
    val ticks = remember(max) { niceTicks(max) }
    var chosen by remember(days) { mutableIntStateOf(-1) }
    val appearance = rememberAppearance(days)
    val colors = Ui.colors
    val measurer = rememberTextMeasurer()
    val point = ledger.prefs.numberStyle.inputPoint
    val day = days.getOrNull(chosen)
    Column(modifier.fillMaxWidth()) {
        Row(Modifier.fillMaxWidth().height(46.dp), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text(if (day == null) title else "${Dates.day(day.date)}, ${Dates.weekday(day.date)}", style = Ui.small, color = colors.soft)
                FitText(money(day?.sum ?: days.sumOf { it.sum }, currency), Ui.figure)
            }
            day?.parts?.sortedByDescending { it.sum }?.take(3)?.let { top ->
                Column(horizontalAlignment = Alignment.End) { top.forEach { LegendLine(it.name, it.color, compact(it.sum, point)) } }
            }
        }
        Canvas(
            Modifier.fillMaxWidth().height(186.dp).appears(appearance).padding(top = 8.dp)
                .semantics { contentDescription = "$title по дням" }
                .pointerInput(days) {
                    val left = AXIS.toPx()
                    fun pick(x: Float) {
                        chosen = ((x - left) / (size.width - left) * days.size).toInt().coerceIn(days.indices)
                    }
                    awaitEachGesture {
                        val down = awaitFirstDown()
                        val before = chosen
                        pick(down.position.x)
                        val same = before == chosen
                        val dragged = horizontalDrag(down.id) { change -> pick(change.position.x); change.consume() }
                        if (same && dragged) chosen = -1
                    }
                },
        ) {
            val left = AXIS.toPx()
            val floor = size.height - 20.dp.toPx()
            val top = 6.dp.toPx()
            val scale = (floor - top) / ticks.last().coerceAtLeast(1)
            grid(measurer, ticks, floor, scale, left, colors.line, colors.soft, point)
            if (days.isEmpty()) return@Canvas
            val slot = (size.width - left) / days.size
            val width = minOf(slot * 0.68f, 24.dp.toPx())
            val gap = 1.dp.toPx()
            val grow = appearance.progress
            days.forEachIndexed { i, column ->
                val x = left + slot * i + (slot - width) / 2
                val height = column.sum * scale * grow
                if (height > 0) {
                    val r = minOf(4.dp.toPx(), width / 2, height)
                    val shape = Path().apply {
                        addRoundRect(RoundRect(Rect(x, floor - height, x + width, floor), topLeft = CornerRadius(r), topRight = CornerRadius(r)))
                    }
                    clipPath(shape) {
                        var y = floor
                        for (part in column.parts) {
                            val h = part.sum * scale * grow
                            // Просвет только между заметными кусками: иначе тонкий верхний повис бы чёрточкой.
                            val above = y - h - (floor - height)
                            val space = if (h > gap * 3 && above > gap * 3) gap else 0f
                            val faded = chosen >= 0 && chosen != i
                            drawRect(if (faded) part.color.copy(alpha = 0.35f) else part.color, Offset(x, y - h + space), Size(width, h - space))
                            y -= h
                        }
                    }
                }
                val every = if (days.size > 16) 5 else if (days.size > 8) 2 else 1
                if (i % every == 0 && days.size - i > every / 2 || i == days.lastIndex) {
                    label(measurer, column.date.dayOfMonth.toString(), x + width / 2, floor + 4.dp.toPx(), if (chosen == i) colors.text else colors.soft)
                }
            }
        }
    }
}

/** Слои по категориям: самая затратная лежит в основании, ширина слоя равна сумме. */
@Composable
fun Pyramid(slices: List<Slice>, title: String, currency: String, modifier: Modifier = Modifier) {
    val layers = slices.sortedBy { it.sum }
    val max = layers.lastOrNull()?.sum ?: 0
    val appearance = rememberAppearance(slices)
    Column(modifier.fillMaxWidth().appears(appearance), verticalArrangement = Arrangement.spacedBy(3.dp)) {
        Row(Modifier.fillMaxWidth().padding(bottom = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(title, style = Ui.small, color = Ui.colors.soft, modifier = Modifier.weight(1f))
            FitText(money(layers.sumOf { it.sum }, currency), Ui.figure)
        }
        for (layer in layers) {
            Row(Modifier.fillMaxWidth().height(26.dp), verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.weight(0.5f), contentAlignment = Alignment.Center) {
                    val part = if (max == 0L) 0f else (layer.sum.toFloat() / max).coerceAtLeast(0.02f)
                    Box(Modifier.fillMaxWidth().grow(appearance, part, centered = true).height(26.dp).clip(RoundedCornerShape(5.dp)).background(layer.color))
                }
                Spacer(Modifier.width(10.dp))
                Row(Modifier.weight(0.5f)) {
                    Text(layer.name, style = Ui.small, color = Ui.colors.text, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f).padding(end = 6.dp))
                    // Точные суммы есть в списке под графиком, здесь хватает целых.
                    Text(money((layer.sum + 50) / 100 * 100, currency), style = Ui.tabular(Ui.small), color = Ui.colors.soft, maxLines = 1)
                }
            }
        }
    }
}

/** Пришло и ушло в одном масштабе, ниже разница. [other]: корректировки, они в эти суммы не входят. */
@Composable
fun Turnover(came: Long, gone: Long, other: Long, currency: String, modifier: Modifier = Modifier) {
    val appearance = rememberAppearance(came to gone)
    val max = maxOf(came, gone)
    Column(modifier.fillMaxWidth().appears(appearance)) {
        for ((title, sum, color) in listOf(Triple("Пришло", came, Ui.colors.income), Triple("Ушло", gone, Ui.colors.expense))) {
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Text(title, style = Ui.small, color = Ui.colors.soft, modifier = Modifier.weight(1f))
                Text(money(sum, currency), style = Ui.tabular(Ui.strong), color = Ui.colors.text)
            }
            Box(Modifier.fillMaxWidth().padding(top = 4.dp, bottom = 12.dp).height(12.dp).clip(RoundedCornerShape(4.dp)).background(Ui.colors.inset)) {
                val part = if (max == 0L) 0f else sum.toFloat() / max
                Box(Modifier.fillMaxWidth().grow(appearance, part).height(12.dp).clip(RoundedCornerShape(4.dp)).background(color))
            }
        }
        TurnoverLine("Разница", came - gone, currency, Ui.strong)
        if (other != 0L) TurnoverLine("Корректировки", other, currency, Ui.small)
    }
}

@Composable
private fun TurnoverLine(title: String, sum: Long, currency: String, style: TextStyle) {
    Row(Modifier.fillMaxWidth().padding(top = 2.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(title, style = Ui.small, color = Ui.colors.soft, modifier = Modifier.weight(1f))
        Text(money(sum, currency, plus = true), style = Ui.tabular(style), color = if (style == Ui.small) Ui.colors.soft else Ui.colors.text)
    }
}

/** Кольцо бюджета: сколько процентов лимита уже потрачено. */
@Composable
fun UsageRing(part: Float, name: String, amounts: String, modifier: Modifier = Modifier, onClick: () -> Unit) {
    val color = usageColor(part)
    val appearance = rememberAppearance(part)
    Column(modifier.appears(appearance).clip(RoundedCornerShape(16.dp)).clickable(onClick = onClick).padding(6.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        Box(Modifier.size(84.dp), contentAlignment = Alignment.Center) {
            Canvas(Modifier.size(84.dp)) {
                val width = 9.dp.toPx()
                val box = Size(size.width - width, size.height - width)
                val at = Offset(width / 2, width / 2)
                drawArc(color.copy(alpha = 0.18f), 0f, 360f, false, at, box, style = Stroke(width))
                val sweep = 360f * part.coerceIn(0f, 1f) * appearance.progress
                if (sweep > 0) drawArc(color, -90f, sweep, false, at, box, style = Stroke(width, cap = if (part < 1f) StrokeCap.Round else StrokeCap.Butt))
            }
            Text(percent(part.toDouble()), style = Ui.strong, color = Ui.colors.text)
        }
        Text(name, style = Ui.small, color = Ui.colors.text, textAlign = TextAlign.Center, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.padding(top = 6.dp))
        Text(amounts, style = Ui.tiny, color = Ui.colors.soft, textAlign = TextAlign.Center, maxLines = 2)
    }
}

data class LineSeries(val name: String, val color: Color, val values: List<Long>)

/**
 * Несколько линий в одном масштабе. Под графиком таблица значений в выбранной точке:
 * она же легенда, поэтому линии различаются не только цветом.
 */
@Composable
fun Lines(series: List<LineSeries>, points: List<String>, axis: List<String>, currency: String, modifier: Modifier = Modifier) {
    val max = series.maxOfOrNull { line -> line.values.maxOrNull() ?: 0 } ?: 0
    val ticks = remember(max) { niceTicks(max) }
    var chosen by remember(points) { mutableIntStateOf(points.lastIndex) }
    val appearance = rememberAppearance(series, millis = 700)
    val colors = Ui.colors
    val measurer = rememberTextMeasurer()
    val point = ledger.prefs.numberStyle.inputPoint
    Column(modifier.fillMaxWidth()) {
        Canvas(
            Modifier.fillMaxWidth().height(180.dp).appears(appearance)
                .semantics { contentDescription = "Линии: " + series.joinToString { it.name } }
                .pointerInput(points) {
                    val left = AXIS.toPx()
                    val right = 8.dp.toPx()
                    fun pick(x: Float) {
                        val step = (size.width - left - right) / (points.size - 1).coerceAtLeast(1)
                        chosen = ((x - left) / step).roundToInt().coerceIn(points.indices)
                    }
                    awaitEachGesture {
                        val down = awaitFirstDown()
                        pick(down.position.x)
                        horizontalDrag(down.id) { change -> pick(change.position.x); change.consume() }
                    }
                },
        ) {
            val left = AXIS.toPx()
            val floor = size.height - 20.dp.toPx()
            val top = 8.dp.toPx()
            val scale = (floor - top) / ticks.last().coerceAtLeast(1)
            grid(measurer, ticks, floor, scale, left, colors.line, colors.soft, point)
            if (points.isEmpty()) return@Canvas
            val step = (size.width - left - 8.dp.toPx()) / (points.size - 1).coerceAtLeast(1)
            fun x(i: Int) = left + step * i
            fun y(value: Long) = floor - value * scale
            drawLine(colors.soft.copy(alpha = 0.6f), Offset(x(chosen), top), Offset(x(chosen), floor), 1.dp.toPx())
            // Линии прочерчиваются слева направо, точка выбранного дня встаёт, когда линия до неё дошла.
            val drawn = left + (size.width - left) * appearance.progress
            clipRect(right = drawn) {
                for (line in series) {
                    val path = Path()
                    line.values.forEachIndexed { i, value -> if (i == 0) path.moveTo(x(i), y(value)) else path.lineTo(x(i), y(value)) }
                    drawPath(path, line.color, style = Stroke(2.dp.toPx(), cap = StrokeCap.Round, join = StrokeJoin.Round))
                }
            }
            if (drawn >= x(chosen)) for (line in series) line.values.getOrNull(chosen)?.let { value ->
                drawCircle(colors.card, 6.dp.toPx(), Offset(x(chosen), y(value)))
                drawCircle(line.color, 4.dp.toPx(), Offset(x(chosen), y(value)))
            }
            axis.forEachIndexed { i, text ->
                if (text.isNotEmpty()) label(measurer, text, x(i), floor + 4.dp.toPx(), if (chosen == i) colors.text else colors.soft)
            }
        }
        Text(points.getOrNull(chosen).orEmpty(), style = Ui.strong, color = colors.text, modifier = Modifier.padding(top = 8.dp, bottom = 4.dp))
        for (line in series) {
            Row(Modifier.fillMaxWidth().padding(vertical = 3.dp), verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.width(16.dp).height(3.dp).clip(CircleShape).background(line.color))
                Text(line.name, style = Ui.small, color = colors.soft, modifier = Modifier.weight(1f).padding(horizontal = 8.dp))
                Text(money(line.values.getOrNull(chosen) ?: 0, currency), style = Ui.tabular(Ui.small), color = colors.text)
            }
        }
    }
}

@Composable
private fun LegendLine(name: String, color: Color, value: String) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.size(7.dp).clip(CircleShape).background(color))
        Text(" $name  ", style = Ui.tiny, color = Ui.colors.soft, maxLines = 1)
        Text(value, style = Ui.tiny, color = Ui.colors.text)
    }
}

private val AXIS = 34.dp

private fun DrawScope.grid(measurer: TextMeasurer, ticks: List<Long>, floor: Float, scale: Float, left: Float, line: Color, ink: Color, point: Char) {
    for (tick in ticks) {
        val y = floor - tick * scale
        drawLine(line, Offset(left, y), Offset(size.width, y), 1.dp.toPx())
        val text = measurer.measure(compact(tick, point), Ui.tiny.copy(color = ink))
        drawText(text, topLeft = Offset(left - text.size.width - 6.dp.toPx(), y - text.size.height / 2f))
    }
}

private fun DrawScope.label(measurer: TextMeasurer, text: String, x: Float, y: Float, ink: Color) {
    val layout = measurer.measure(text, Ui.tiny.copy(color = ink), maxLines = 1)
    drawText(layout, topLeft = Offset((x - layout.size.width / 2f).coerceIn(0f, size.width - layout.size.width), y))
}

/** Круглые деления шкалы от нуля до значения не меньше [max] (в копейках). */
fun niceTicks(max: Long): List<Long> {
    val rough = maxOf(max, 100L) / 3.0
    var unit = 100.0
    while (unit * 10 <= rough) unit *= 10
    val step = listOf(1.0, 2.0, 2.5, 5.0, 10.0).map { it * unit }.first { it >= rough }.toLong().coerceAtLeast(100)
    val count = ((max + step - 1) / step).coerceAtLeast(1)
    return (0..count).map { it * step }
}
