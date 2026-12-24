package app.exchequer.ui.parts

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.drag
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
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyHorizontalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.input.pointer.PointerInputScope
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import app.exchequer.R
import app.exchequer.data.Keys
import app.exchequer.data.Standard
import app.exchequer.ui.IconCatalog
import app.exchequer.ui.Ui
import app.exchequer.ui.actions
import app.exchequer.ui.ledger
import android.graphics.Color as AndroidColor

private const val MAX_OWN_COLORS = 24
private const val ICONS_IN_ROW = 5

/** Два ряда цветов с прокруткой. Свои цвета первыми, в конце серый «+» с палитрой. */
@Composable
fun ColorRows(chosen: Int, onChoose: (Int) -> Unit, modifier: Modifier = Modifier) {
    val own = ledger.prefs.customColors
    val actions = actions
    var palette by remember { mutableStateOf(false) }
    val colors = remember(own) { (own + Standard.palette).distinct() }
    LazyHorizontalGrid(
        GridCells.Fixed(2), modifier.fillMaxWidth().height(108.dp), contentPadding = PaddingValues(horizontal = 14.dp),
        horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        items(colors, key = { it }) { color ->
            val on = color == chosen
            Box(
                Modifier.size(50.dp).clip(CircleShape).clickable { onChoose(color) }.semantics { contentDescription = "Цвет ${"%06X".format(color and 0xFFFFFF)}"; selected = on },
                contentAlignment = Alignment.Center,
            ) {
                if (on) Box(Modifier.size(48.dp).border(2.5.dp, Ui.colors.text, CircleShape))
                Box(Modifier.size(38.dp).clip(CircleShape).background(Color(color)))
            }
        }
        item(key = "own") {
            Box(Modifier.size(50.dp).clip(CircleShape).clickable(onClickLabel = "Свой цвет") { palette = true }, contentAlignment = Alignment.Center) {
                Box(Modifier.size(38.dp).clip(CircleShape).background(Ui.colors.soft.copy(alpha = 0.35f)), contentAlignment = Alignment.Center) {
                    Icon(painterResource(R.drawable.ic_plus), "Свой цвет", Modifier.size(20.dp), tint = Ui.colors.text)
                }
            }
        }
    }
    if (palette) {
        PaletteDialog(chosen, { color ->
            palette = false
            actions.set(Keys.CUSTOM_COLORS, (listOf(color) + own).distinct().take(MAX_OWN_COLORS).joinToString(";"))
            onChoose(color)
        }, { palette = false })
    }
}

/** Квадратная палитра: по горизонтали насыщенность, по вертикали яркость, ниже полоса оттенков. */
@Composable
private fun PaletteDialog(start: Int, onDone: (Int) -> Unit, onClose: () -> Unit) {
    val hsv = remember { FloatArray(3).also { AndroidColor.colorToHSV(start, it) } }
    var hue by remember { mutableFloatStateOf(hsv[0]) }
    var saturation by remember { mutableFloatStateOf(hsv[1]) }
    var value by remember { mutableFloatStateOf(hsv[2]) }
    val color = Color.hsv(hue, saturation, value)
    AskDialog("Свой цвет", "", yes = "Выбрать", onYes = { onDone(color.toArgb()) }, onNo = onClose) {
        Canvas(
            Modifier.fillMaxWidth().aspectRatio(1f).clip(RoundedCornerShape(16.dp)).semantics { contentDescription = "Насыщенность и яркость" }
                .pointerInput(Unit) { track { x, y -> saturation = x; value = 1 - y } },
        ) {
            drawRect(Brush.horizontalGradient(listOf(Color.White, Color.hsv(hue, 1f, 1f))))
            drawRect(Brush.verticalGradient(listOf(Color.Transparent, Color.Black)))
            val at = Offset(saturation * size.width, (1 - value) * size.height)
            drawCircle(Color.White, 11.dp.toPx(), at, style = Stroke(3.dp.toPx()))
            drawCircle(Color.Black.copy(alpha = 0.4f), 12.5.dp.toPx(), at, style = Stroke(1.dp.toPx()))
        }
        Canvas(
            Modifier.fillMaxWidth().height(30.dp).clip(CircleShape).semantics { contentDescription = "Оттенок" }
                .pointerInput(Unit) { track { x, _ -> hue = (x * 360f).coerceAtMost(359.9f) } },
        ) {
            drawRect(Brush.horizontalGradient((0..6).map { Color.hsv(it * 60f % 360f, 1f, 1f) }))
            drawCircle(Color.White, 12.dp.toPx(), Offset((hue / 360f * size.width).coerceIn(14.dp.toPx(), size.width - 14.dp.toPx()), size.height / 2), style = Stroke(3.dp.toPx()))
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.size(34.dp).clip(CircleShape).background(color))
            Spacer(Modifier.width(10.dp))
            Text("#%06X".format(color.toArgb() and 0xFFFFFF), style = Ui.medium, color = Ui.colors.soft)
        }
    }
}

/** Положение пальца в долях ширины и высоты: по касанию и пока ведут. */
private suspend fun PointerInputScope.track(onMove: (Float, Float) -> Unit) = awaitEachGesture {
    val down = awaitFirstDown()
    fun move(at: Offset) = onMove((at.x / size.width).coerceIn(0f, 1f), (at.y / size.height).coerceIn(0f, 1f))
    move(down.position)
    drag(down.id) { change ->
        move(change.position)
        change.consume()
    }
}

/** Все иконки набора по группам. */
@Composable
fun IconGroups(chosen: String, color: Int, onChoose: (String) -> Unit, modifier: Modifier = Modifier) {
    Column(modifier.fillMaxWidth()) {
        for (group in IconCatalog.groups) {
            SectionTitle(group.title, Modifier.padding(horizontal = 12.dp))
            for (line in group.icons.chunked(ICONS_IN_ROW)) Row(Modifier.fillMaxWidth().padding(horizontal = 12.dp)) {
                repeat(ICONS_IN_ROW) { i ->
                    val icon = line.getOrNull(i)
                    if (icon == null) {
                        Spacer(Modifier.weight(1f))
                        return@repeat
                    }
                    val on = icon.name == chosen
                    Box(
                        Modifier.weight(1f).height(66.dp).padding(2.dp).clip(RoundedCornerShape(16.dp)).background(if (on) Color(color).copy(alpha = 0.22f) else Color.Transparent)
                            .then(if (on) Modifier.border(2.dp, Ui.colors.accent, RoundedCornerShape(16.dp)) else Modifier)
                            .clickable { onChoose(icon.name) }.semantics { contentDescription = "Иконка ${icon.name}"; selected = on },
                        contentAlignment = Alignment.Center,
                    ) { PlainIcon(icon.name, 48.dp) }
                }
            }
        }
    }
}
