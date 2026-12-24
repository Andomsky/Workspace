package app.exchequer.ui.parts

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.ColorMatrix
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.res.imageResource
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import app.exchequer.data.IconStyle
import app.exchequer.ui.IconCatalog
import app.exchequer.ui.Ui
import app.exchequer.ui.ledger
import kotlin.math.roundToInt

/** Смешивает цвета в sRGB, как на макетах: доля [part] достаётся второму. */
fun mix(a: Color, b: Color, part: Float) = Color(
    red = a.red * (1 - part) + b.red * part,
    green = a.green * (1 - part) + b.green * part,
    blue = a.blue * (1 - part) + b.blue * part,
)

/**
 * Круглый значок категории или счёта в стиле из настроек.
 * [selected]: вторая окантовка и галочка. [off]: серый, для выключенных операций.
 */
@Composable
fun Badge(
    icon: String,
    color: Int,
    size: Dp,
    modifier: Modifier = Modifier,
    selected: Boolean = false,
    off: Boolean = false,
    style: IconStyle = ledger.prefs.iconStyle,
) {
    val colors = Ui.colors
    val asset = IconCatalog[icon]
    val image = ImageBitmap.imageResource(asset.image)
    val edge = ImageBitmap.imageResource(asset.edge)
    val own = if (off) colors.soft else Color(color)
    val tint = remember(own) { ColorFilter.colorMatrix(tintMatrix(own)) }
    val gray = remember { ColorFilter.colorMatrix(ColorMatrix().apply { setToSaturation(0f) }) }

    Canvas(modifier.size(size)) {
        val gap = if (selected) this.size.minDimension * 0.09f else 0f
        val d = this.size.minDimension - gap * 2
        when (style) {
            IconStyle.RING -> {
                ring(own, colors.edge, d, if (off) 0.55f else 1f)
                val side = d * 0.64f
                icon(edge, side, ColorFilter.tint(colors.edge), if (off) 0.4f else 1f)
                icon(image, side, gray.takeIf { off }, if (off) 0.55f else 1f)
            }
            IconStyle.TINTED -> {
                drawCircle(mix(own, colors.background, 0.78f), radius = d / 2)
                icon(image, d * 0.72f, tint, if (off) 0.6f else 1f)
            }
        }
        if (selected) {
            val width = gap * 0.55f
            drawCircle(colors.accent, radius = this.size.minDimension / 2 - width / 2, style = Stroke(width))
            check(colors.accent, colors.onAccent)
        }
    }
}

/** Цветное кольцо с тонкой тёмной окантовкой снаружи и внутри, середина прозрачная. */
private fun DrawScope.ring(color: Color, edge: Color, d: Float, alpha: Float) {
    val line = maxOf(d * 2f / 128f, 0.75.dp.toPx())
    val body = d * 10f / 128f
    val full = body + line * 2
    drawCircle(edge, radius = d / 2 - full / 2, style = Stroke(full), alpha = alpha)
    drawCircle(color, radius = d / 2 - full / 2, style = Stroke(body), alpha = alpha)
}

private fun DrawScope.icon(image: ImageBitmap, side: Float, filter: ColorFilter?, alpha: Float) {
    val px = side.roundToInt()
    drawImage(
        image,
        dstOffset = IntOffset(((size.width - px) / 2).roundToInt(), ((size.height - px) / 2).roundToInt()),
        dstSize = IntSize(px, px),
        alpha = alpha,
        colorFilter = filter,
        filterQuality = FilterQuality.High,
    )
}

private fun DrawScope.check(back: Color, mark: Color) {
    val r = size.minDimension * 0.17f
    val c = Offset(size.width - r, size.height - r)
    drawCircle(back, r, c)
    val stroke = r * 0.28f
    val a = c + Offset(-r * 0.42f, r * 0.02f)
    val b = c + Offset(-r * 0.1f, r * 0.34f)
    val e = c + Offset(r * 0.44f, -r * 0.3f)
    drawLine(mark, a, b, stroke, StrokeCap.Round)
    drawLine(mark, b, e, stroke, StrokeCap.Round)
}

/** Перекраска по яркости: тени уходят в тёмный оттенок цвета категории, блики в светлый. */
private fun tintMatrix(color: Color): ColorMatrix {
    val low = mix(color, Color.Black, 0.55f)
    val high = mix(color, Color.White, 0.55f)
    fun row(l: Float, h: Float): FloatArray {
        val k = (h - l) / 0.65f
        return floatArrayOf(0.299f * k, 0.587f * k, 0.114f * k, 0f, (l - 0.25f * k) * 255f)
    }
    return ColorMatrix(
        row(low.red, high.red) + row(low.green, high.green) + row(low.blue, high.blue) + floatArrayOf(0f, 0f, 0f, 1f, 0f),
    )
}

/** Значок погашения долгов: круглый, как у категорий, но цвет задаёт тема, а не пользователь. */
@Composable
fun RepaidBadge(size: Dp, modifier: Modifier = Modifier) = Badge("cards", Ui.colors.repaid.toArgb(), size, modifier)

/** Одна иконка без круга: в выборе иконки и внутри кружка бюджета. */
@Composable
fun PlainIcon(icon: String, size: Dp, modifier: Modifier = Modifier) {
    val image = ImageBitmap.imageResource(IconCatalog[icon].image)
    Canvas(modifier.size(size)) { icon(image, this.size.minDimension, null, 1f) }
}
