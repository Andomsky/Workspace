package app.exchequer.ui.parts

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.tween
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.layout
import androidx.compose.ui.node.GlobalPositionAwareModifierNode
import androidx.compose.ui.node.ModifierNodeElement
import androidx.compose.ui.node.UnplacedAwareModifierNode
import androidx.compose.ui.platform.InspectorInfo
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import kotlin.math.roundToInt

/** Сколько панелей и меню сейчас лежит поверх экрана. Пока они есть, графики под ними считаются скрытыми. */
@Stable
class Curtain {
    var covers by mutableIntStateOf(0)
        internal set
}

val LocalCurtain = staticCompositionLocalOf { Curtain() }

/** Ставят в то, что закрывает экран: в выдвижную панель и боковое меню. */
@Composable
fun CoversScreen() {
    val curtain = LocalCurtain.current
    DisposableEffect(curtain) {
        curtain.covers++
        onDispose { curtain.covers-- }
    }
}

/** Ход появления объекта от 0 до 1. Чтобы он знал, видно ли объект, тому нужен [appears]. */
@Stable
class Appearance {
    internal var onScreen by mutableStateOf(false)
    internal var value by mutableStateOf(Animatable(0f))
    internal var everShown = false

    val progress: Float get() = value.value
}

/**
 * Появление проигрывается каждый раз, когда объект снова показался пользователю, что бы его ни скрывало: прокрутка,
 * другая вкладка или экран, панель поверх, свёрнутое приложение или погасший экран. И каждый раз, когда сменились
 * данные [key].
 */
@Composable
fun rememberAppearance(key: Any?, millis: Int = 500): Appearance {
    val appearance = remember { Appearance() }
    val covered = LocalCurtain.current.covers > 0
    val shown = appearance.onScreen && !covered
    val returns = rememberReturns()
    val value = remember(key, shown, returns) {
        // Закрытое панелью просвечивает из-под неё, поэтому остаётся нарисованным целиком. Уехавшее с экрана ждёт
        // возврата пустым, иначе на один кадр мигнуло бы готовым.
        Animatable(if (covered && appearance.onScreen && appearance.everShown) 1f else 0f).also {
            appearance.value = it
            if (shown) appearance.everShown = true
        }
    }
    LaunchedEffect(value) { if (shown) value.animateTo(1f, tween(millis, easing = FastOutSlowInEasing)) }
    return appearance
}

/** Сколько раз приложение возвращали на экран после того, как его свернули. */
@Composable
private fun rememberReturns(): Int {
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    var returns by remember { mutableIntStateOf(0) }
    DisposableEffect(lifecycle) {
        var away = false
        val observer = LifecycleEventObserver { _, event ->
            if (event == Lifecycle.Event.ON_STOP) away = true
            if (event == Lifecycle.Event.ON_START && away) {
                away = false
                returns++
            }
        }
        lifecycle.addObserver(observer)
        onDispose { lifecycle.removeObserver(observer) }
    }
    return returns
}

/** Следит, видно ли объект. Показался: видна треть, скрылся: не видно совсем, чтобы у края экрана анимация не дёргалась. */
fun Modifier.appears(appearance: Appearance): Modifier = this then AppearElement(appearance)

private data class AppearElement(val appearance: Appearance) : ModifierNodeElement<AppearNode>() {
    override fun create() = AppearNode(appearance)

    override fun update(node: AppearNode) {
        node.appearance = appearance
    }

    override fun InspectorInfo.inspectableProperties() {
        name = "appears"
    }
}

/**
 * Длинный список не уничтожает уехавшую строку, а придерживает её: о своём новом месте она не узнаёт, потому что
 * места у неё больше нет. Об этом сообщает только [onUnplaced].
 */
private class AppearNode(var appearance: Appearance) : Modifier.Node(), GlobalPositionAwareModifierNode, UnplacedAwareModifierNode {
    override fun onGloballyPositioned(coordinates: LayoutCoordinates) {
        val height = coordinates.size.height
        val part = if (height == 0 || !coordinates.isAttached) 0f else coordinates.boundsInWindow().height / height
        if (!appearance.onScreen && part >= 0.33f) appearance.onScreen = true
        if (appearance.onScreen && part <= 0f) appearance.onScreen = false
    }

    override fun onUnplaced() {
        appearance.onScreen = false
    }

    override fun onReset() {
        appearance.onScreen = false
    }
}

/** Занимает [part] ширины и растёт до неё вместе с появлением. Раскладка пересчитывается без перерисовки всего экрана. */
fun Modifier.grow(appearance: Appearance, part: Float, centered: Boolean = false): Modifier = layout { measurable, bounds ->
    val width = (bounds.maxWidth * part.coerceIn(0f, 1f) * appearance.progress).roundToInt()
    val shape = measurable.measure(bounds.copy(minWidth = width, maxWidth = width))
    layout(bounds.maxWidth, shape.height) { shape.place(if (centered) (bounds.maxWidth - width) / 2 else 0, 0) }
}
