package app.exchequer.ui.budgets

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import app.exchequer.ui.Ui
import app.exchequer.ui.ledger
import app.exchequer.ui.parts.PlainIcon

private const val MAX_ICONS = 6

/** Круглый значок бюджета: рамка набрана из цветов его категорий, внутри до шести их иконок. */
@Composable
fun BudgetBadge(categoryIds: Set<Long>, size: Dp, modifier: Modifier = Modifier, off: Boolean = false) {
    val data = ledger
    val categories = data.categories.filter { it.id in categoryIds }
    val colors = categories.map { Color(it.color) }.distinct().ifEmpty { listOf(Ui.colors.soft) }
    val edge = Ui.colors.edge
    Box(modifier.size(size).alpha(if (off) 0.45f else 1f), contentAlignment = Alignment.Center) {
        Canvas(Modifier.size(size)) {
            val d = this.size.minDimension
            val line = maxOf(d * 2f / 128f, 0.75.dp.toPx())
            val body = d * 9f / 128f
            val full = body + line * 2
            val box = Size(d - full, d - full)
            val at = Offset(full / 2, full / 2)
            drawArc(edge, 0f, 360f, false, at, box, style = Stroke(full))
            val sweep = 360f / colors.size
            colors.forEachIndexed { i, color -> drawArc(color, -90f + sweep * i, sweep, false, at, box, style = Stroke(body)) }
        }
        val icons = categories.take(MAX_ICONS).map { it.icon }
        val rows = when (icons.size) {
            0, 1, 2 -> listOf(icons)
            3 -> listOf(icons.take(1), icons.drop(1))
            4 -> icons.chunked(2)
            else -> icons.chunked(3)
        }
        val side = when (icons.size) {
            0, 1 -> size * 0.56f
            2 -> size * 0.34f
            3, 4 -> size * 0.29f
            else -> size * 0.235f
        }
        Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(size * 0.02f)) {
            for (row in rows) Row(horizontalArrangement = Arrangement.spacedBy(size * 0.015f)) { row.forEach { PlainIcon(it, side) } }
        }
    }
}
