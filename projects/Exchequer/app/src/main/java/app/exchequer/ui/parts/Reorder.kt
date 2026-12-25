package app.exchequer.ui.parts

import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.VisibilityThreshold
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.gestures.animateScrollBy
import androidx.compose.foundation.gestures.detectDragGesturesAfterLongPress
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.lazy.LazyItemScope
import androidx.compose.foundation.lazy.LazyListItemInfo
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedback
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.LocalPinnableContainer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

/**
 * Перестановка строк списка пальцем.
 *
 * Поднятая строка всегда едет точно под пальцем: хранится её место на экране, а не сдвиг от своей строки,
 * поэтому ни обмен с соседом, ни прокрутка её не дёргают. Соседи уступают место плавно, у края список
 * прокручивается сам, отпущенная строка доезжает до места.
 */
@Stable
class Reorder(
    private val list: LazyListState,
    private val scope: CoroutineScope,
    private val haptic: HapticFeedback,
    /** Высота полосы у края, где список едет сам, и заметное движение пальца. */
    private val edge: Float,
    private val slop: Float,
) {
    /** Ключи строк в нынешнем порядке. Меняться местами могут только строки одной группы. */
    internal var groups: List<List<Any>> = emptyList()
    internal var onMove: (Any, Any) -> Unit = { _, _ -> }
    internal var onDone: () -> Unit = {}

    var lifted by mutableStateOf<Any?>(null)
        private set
    private var landing by mutableStateOf<Any?>(null)

    /** Верх поднятой строки относительно верха списка. [finger] может уйти за край, строка остаётся на экране. */
    private var top by mutableFloatStateOf(0f)
    private var finger = 0f

    /** Откуда строку подняли: список едет сам только в ту сторону, куда её от этого места повели. */
    private var from = 0f

    /** Сколько отпущенной строке осталось до своего места. */
    private var rest by mutableFloatStateOf(0f)

    private fun row(key: Any): LazyListItemInfo? = list.layoutInfo.visibleItemsInfo.firstOrNull { it.key == key }

    private fun neighbour(key: Any, step: Int): Any? =
        groups.firstOrNull { key in it }?.let { group -> group.getOrNull(group.indexOf(key) + step) }

    internal fun moves(key: Any) = key == lifted || key == landing

    /** Насколько нарисовать строку в стороне от места, которое ей отвёл список. */
    internal fun shift(key: Any): Float = when (key) {
        lifted -> row(key)?.let { top - it.offset } ?: 0f
        landing -> rest
        else -> 0f
    }

    internal fun lift(key: Any) {
        val row = row(key) ?: return
        top = row.offset + shift(key)
        finger = top
        from = top
        landing = null
        lifted = key
        haptic.performHapticFeedback(HapticFeedbackType.LongPress)
    }

    internal fun drag(by: Float) {
        val row = lifted?.let(::row) ?: return
        val view = list.layoutInfo
        finger += by
        top = finger.coerceIn(view.viewportStartOffset - row.size / 2f, view.viewportEndOffset - row.size / 2f)
    }

    internal fun drop() {
        val key = lifted ?: return
        val row = row(key)
        if (row != null) {
            // Быстрый рывок мог закончиться раньше, чем список перестроился.
            val slot = exchange(key, row)
            rest = top - slot
            landing = key
            val hidden = hidden(slot, row.size)
            if (hidden != 0) scope.launch { list.animateScrollBy(hidden.toFloat()) }
        }
        lifted = null
        onDone()
        scope.launch {
            animate(rest, 0f, animationSpec = spring(stiffness = Spring.StiffnessMediumLow, visibilityThreshold = 0.5f)) { value, _ ->
                if (landing == key) rest = value
            }
            if (landing == key) landing = null
        }
    }

    /** Сколько прокрутить, чтобы место [slot] было видно целиком: вниз больше нуля, вверх меньше. */
    private fun hidden(slot: Int, size: Int): Int {
        val below = slot + size - list.layoutInfo.viewportEndOffset
        val above = list.layoutInfo.viewportStartOffset - slot
        return if (below > 0) below else if (above > 0) -above else 0
    }

    /** Раз в кадр, пока строку держат: список к этому моменту уже разложен по прошлому обмену. */
    internal suspend fun follow() {
        var before = withFrameNanos { it }
        while (true) {
            withFrameNanos { now ->
                val seconds = ((now - before) / 1e9f).coerceAtMost(0.05f)
                before = now
                lifted?.let { key ->
                    row(key)?.let { scroll(key, it, seconds) }
                    row(key)?.let { exchange(key, it) }
                }
            }
        }
    }

    /**
     * Чем ближе к краю, тем быстрее. Едем, пока есть с кем меняться и пока место строки не видно целиком.
     * Строку могли взять у самого края и повести внутрь списка: тогда стоим.
     */
    private fun scroll(key: Any, row: LazyListItemInfo, seconds: Float) {
        val view = list.layoutInfo
        val hidden = hidden(row.offset, row.size)
        val above = (view.viewportStartOffset + edge - top) / edge
        val below = (top + row.size - (view.viewportEndOffset - edge)) / edge
        val speed = when {
            above > 0 && finger < from - slop && (neighbour(key, -1) != null || hidden < 0) -> -minOf(above, 1.5f)
            below > 0 && finger > from + slop && (neighbour(key, 1) != null || hidden > 0) -> minOf(below, 1.5f)
            else -> return
        }
        list.dispatchRawDelta(speed * edge * 9f * seconds)
    }

    /**
     * Обмен со всеми соседями, чью середину прошёл край поднятой строки. Обратное условие после такого обмена
     * не выполняется при любых высотах, поэтому строки не мигают туда-сюда. Новое место должно быть видно:
     * строку, уехавшую за край, список перестал бы рисовать. Тогда ждём, пока докрутит.
     *
     * Список перестроится только к следующему кадру, но места ещё не пройденных соседей от обменов не меняются.
     * Возвращает новое место строки.
     */
    private fun exchange(key: Any, row: LazyListItemInfo): Int {
        val view = list.layoutInfo
        var slot = row.offset
        var moved = false
        while (true) {
            val above = neighbour(key, -1)?.let(::row)?.takeIf { it.offset < slot && slot <= row.offset }
            val below = neighbour(key, 1)?.let(::row)?.takeIf { it.offset > slot && slot >= row.offset }
            if (above != null && top < above.offset + above.size / 2f && above.offset + row.size > view.viewportStartOffset + 1) {
                swap(key, above.key)
                slot = above.offset
            } else if (below != null && top + row.size > below.offset + below.size / 2f && below.offset + below.size - row.size < view.viewportEndOffset - 1) {
                swap(key, below.key)
                slot = below.offset + below.size - row.size
            } else {
                break
            }
            moved = true
        }
        if (moved) haptic.performHapticFeedback(HapticFeedbackType.SegmentFrequentTick)
        return slot
    }

    private fun swap(key: Any, other: Any) {
        // Список запоминает верхнюю видимую строку по ключу и уезжает вслед за ней. Просим держаться за место.
        list.requestScrollToItem(list.firstVisibleItemIndex, list.firstVisibleItemScrollOffset)
        groups = groups.map { group -> if (key in group) group.swapped(key, other) { it } else group }
        onMove(key, other)
    }

    /** Для TalkBack: сдвинуть на одну строку без перетаскивания. */
    internal fun nudge(key: Any, step: Int): Boolean {
        val other = neighbour(key, step) ?: return false
        swap(key, other)
        onDone()
        return true
    }
}

/** [onMove] меняет две строки местами на экране, [onDone] сохраняет порядок, когда строку отпустили. */
@Composable
fun rememberReorder(list: LazyListState, groups: List<List<Any>>, onMove: (Any, Any) -> Unit, onDone: () -> Unit): Reorder {
    val scope = rememberCoroutineScope()
    val haptic = LocalHapticFeedback.current
    val density = LocalDensity.current
    val reorder = remember(list) { with(density) { Reorder(list, scope, haptic, edge = 72.dp.toPx(), slop = 8.dp.toPx()) } }
    SideEffect {
        reorder.groups = groups
        reorder.onMove = onMove
        reorder.onDone = onDone
    }
    LaunchedEffect(reorder.lifted) { if (reorder.lifted != null) reorder.follow() }
    return reorder
}

/** Строка, которую можно переставить. За что её держать, решает содержимое: [holdToMove] или [dragToMove]. */
@Composable
fun LazyItemScope.Movable(reorder: Reorder, key: Any, modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    val moves = reorder.moves(key)
    val height by animateFloatAsState(if (reorder.lifted == key) 1f else 0f, spring(stiffness = Spring.StiffnessMediumLow), label = "подъём строки")
    // Пока строку держат, список не должен её выбросить, даже если она уехала за край.
    val pin = LocalPinnableContainer.current
    DisposableEffect(moves, pin) {
        val handle = if (moves) pin?.pin() else null
        onDispose { handle?.release() }
    }
    Box(
        modifier.zIndex(if (moves) 1f else 0f).animateItem(
            fadeInSpec = null, fadeOutSpec = null,
            placementSpec = if (moves) null else spring(stiffness = Spring.StiffnessMediumLow, visibilityThreshold = IntOffset.VisibilityThreshold),
        ).graphicsLayer {
            translationY = reorder.shift(key)
            shadowElevation = LIFT.toPx() * height
            shape = CardShape
        }.semantics {
            customActions = listOf(
                CustomAccessibilityAction("Передвинуть выше") { reorder.nudge(key, -1) },
                CustomAccessibilityAction("Передвинуть ниже") { reorder.nudge(key, 1) },
            )
        },
    ) { content() }
}

private val LIFT: Dp = 10.dp

/** Строку поднимает удержание в любом её месте, обычное нажатие и прокрутка работают как прежде. */
fun Modifier.holdToMove(reorder: Reorder, key: Any): Modifier = pointerInput(reorder, key) {
    detectDragGesturesAfterLongPress(
        onDragStart = { reorder.lift(key) }, onDragEnd = reorder::drop, onDragCancel = reorder::drop,
        onDrag = { change, by -> change.consume(); reorder.drag(by.y) },
    )
}

/** Строку сразу тянут за ручку. */
fun Modifier.dragToMove(reorder: Reorder, key: Any): Modifier = pointerInput(reorder, key) {
    detectVerticalDragGestures(
        onDragStart = { reorder.lift(key) }, onDragEnd = reorder::drop, onDragCancel = reorder::drop,
        onVerticalDrag = { change, by -> change.consume(); reorder.drag(by) },
    )
}

/** Меняет местами два элемента списка. */
fun <T> List<T>.swapped(a: Any, b: Any, key: (T) -> Any): List<T> {
    val i = indexOfFirst { key(it) == a }
    val j = indexOfFirst { key(it) == b }
    return if (i < 0 || j < 0) this else toMutableList().also { it[i] = this[j]; it[j] = this[i] }
}
