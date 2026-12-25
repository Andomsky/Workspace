package app.exchequer.ui.parts

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import app.exchequer.ui.Ui
import kotlin.math.PI
import kotlin.math.cos

/** Поле рисунка 24 × 24. [LIFT]: насколько поднимается дужка, [SPAN]: её ширина, [BEND]: где у закрытой начинается изгиб. */
private const val LIFT = 2.4f
private const val SPAN = 10f
private const val BEND = 8.4f

/** Правая ножка дужки закреплена в корпусе, вокруг неё дужка и поворачивается. */
private const val HINGE = 17f

/** Доля времени, за которую дужка поднимается. Остальное время она поворачивается. */
private const val LIFTING = 0.4f

/** Замок. Открываясь, дужка сначала вынимает из корпуса левую ножку, потом поворачивается вокруг правой вбок. */
@Composable
fun Padlock(locked: Boolean, tint: Color, modifier: Modifier = Modifier) {
    val open by animateFloatAsState(if (locked) 0f else 1f, tween(480, easing = LinearEasing), label = "дужка замка")
    Canvas(modifier) {
        val up = LIFT * FastOutSlowInEasing.transform((open / LIFTING).coerceAtMost(1f))
        val turn = FastOutSlowInEasing.transform(((open - LIFTING) / (1 - LIFTING)).coerceAtLeast(0f))
        val line = Stroke(1.8f, cap = StrokeCap.Round, join = StrokeJoin.Round)
        withTransform({
            scale(size.width / 24, size.height / 24, Offset.Zero)
            // Замок стоит посередине поля. Открытый шире и выше закрытого, поэтому по пути сдвигается.
            translate(left = -3 * turn, top = up / 2 - 0.7f)
        }) {
            drawRoundRect(tint, Offset(3f, 11f), Size(18f, 11f), CornerRadius(2f), line)
            // Поворот виден сбоку: свободная ножка проходит перед закреплённой и оказывается с другой стороны.
            val free = HINGE - SPAN * cos(PI * turn).toFloat()
            val bend = BEND - up
            val start = if (free < HINGE) 180f else 0f
            val shackle = Path().apply {
                moveTo(free, 11 - up)
                lineTo(free, bend)
                arcTo(Rect(minOf(free, HINGE), bend - 5, maxOf(free, HINGE), bend + 5), start, 2 * start - 180, false)
                lineTo(HINGE, 11f)
            }
            drawPath(shackle, tint, style = line)
        }
    }
}

/** Кнопка-замок. Закрытый залит цветом: видно, что он держит. */
@Composable
fun LockButton(locked: Boolean, label: String, onClick: () -> Unit, modifier: Modifier = Modifier, size: Dp = 36.dp) {
    val back by animateColorAsState(if (locked) Ui.colors.accentSoft else Ui.colors.accentSoft.copy(alpha = 0f), tween(320), label = "фон замка")
    Box(
        modifier.size(size).clip(CircleShape).background(back).clickable(role = Role.Button, onClick = onClick).semantics { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) { Padlock(locked, if (locked) Ui.colors.accent else Ui.colors.soft, Modifier.size(size * 0.54f)) }
}
