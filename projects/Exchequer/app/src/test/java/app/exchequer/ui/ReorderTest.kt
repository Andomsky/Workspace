package app.exchequer.ui

import android.app.Application
import androidx.activity.ComponentActivity
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.unit.dp
import app.exchequer.ui.parts.Movable
import app.exchequer.ui.parts.holdToMove
import app.exchequer.ui.parts.rememberReorder
import app.exchequer.ui.parts.swapped
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import kotlin.math.abs

/** Следит за перестановкой покадрово: строка не отстаёт от пальца, соседи не прыгают, список не уезжает. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "w400dp-h800dp-mdpi", application = Application::class)
class ReorderTest {
    @get:Rule val rule = createAndroidComposeRule<ComponentActivity>()
    private val list = LazyListState()
    private var first by mutableStateOf(('a'..'l').map { it.toString() })
    private var second by mutableStateOf(listOf("x", "y", "z"))
    private var saved = 0

    /** Высоты нарочно разные: на них перестановка обычно и мигает. */
    private fun height(row: String) = when (row[0].code % 3) { 0 -> 60; 1 -> 130; else -> 90 }

    private fun show(header: Boolean) {
        rule.setContent {
            val reorder = rememberReorder(
                list, listOf(first, second),
                onMove = { a, b -> first = first.swapped(a, b) { it }; second = second.swapped(a, b) { it } },
                onDone = { saved++ },
            )
            LazyColumn(Modifier.height(600.dp), list, PaddingValues(bottom = 20.dp)) {
                if (header) item(key = "header") { Box(Modifier.fillMaxWidth().height(80.dp).testTag("header")) }
                items(first, key = { it }) { Movable(reorder, it) { Box(Modifier.fillMaxWidth().height(height(it).dp).testTag(it).holdToMove(reorder, it)) } }
                item(key = "title") { Box(Modifier.fillMaxWidth().height(40.dp)) }
                items(second, key = { it }) { Movable(reorder, it) { Box(Modifier.fillMaxWidth().height(height(it).dp).testTag(it).holdToMove(reorder, it)) } }
            }
        }
        rule.waitForIdle()
        rule.mainClock.autoAdvance = false
    }

    private fun top(row: String): Float = rule.onNodeWithTag(row).fetchSemanticsNode().positionInRoot.y
    private fun visible() = list.layoutInfo.visibleItemsInfo.map { it.key.toString() }.filter { it.length == 1 }

    private fun hold(row: String) {
        rule.onNodeWithTag(row).performTouchInput { down(center) }
        rule.mainClock.advanceTimeBy(700)
    }

    /** Ведёт палец на [by] точек шагами по [step] и сверяет каждый кадр. [scrolls]: список прокручивается сам. */
    private fun drag(row: String, by: Int, step: Int, scrolls: Boolean = false) {
        val start = top(row)
        val others = visible().filter { it != row }.associateWith(::top).toMutableMap()
        var gone = 0
        while (abs(gone) < abs(by)) {
            val d = if (by > 0) step else -step
            gone += d
            rule.onRoot().performTouchInput { moveBy(Offset(0f, d.toFloat())) }
            rule.mainClock.advanceTimeByFrame()
            check(row, others, if (scrolls) null else start + gone)
        }
    }

    private fun check(row: String, others: MutableMap<String, Float>, expected: Float?) {
        val now = top(row)
        if (expected != null) assertEquals("строка под пальцем", expected, now, 2f)
        for (other in visible()) {
            if (other == row) continue
            val y = top(other)
            others.put(other, y)?.let { before -> assertTrue("$other прыгнула с $before на $y", abs(y - before) <= 45f) }
        }
    }

    private fun release(row: String) {
        var before = top(row)
        rule.onRoot().performTouchInput { up() }
        repeat(60) {
            rule.mainClock.advanceTimeByFrame()
            val now = top(row)
            assertTrue("после отпускания $row прыгнула с $before на $now", abs(now - before) <= 45f)
            before = now
        }
        rule.mainClock.advanceTimeBy(1_000)
        val slot = list.layoutInfo.visibleItemsInfo.first { it.key == row }
        assertEquals("доехала до места", slot.offset.toFloat(), top(row), 1f)
        assertEquals(1, saved)
    }

    @Test fun `вверх до самого верха, список остаётся на месте`() {
        show(header = false)
        hold("d"); drag("d", by = -330, step = 10)
        assertEquals(0 to 0, list.firstVisibleItemIndex to list.firstVisibleItemScrollOffset)
        release("d")
        assertEquals("dabc", first.take(4).joinToString(""))
        assertEquals("список не уехал", 0 to 0, list.firstVisibleItemIndex to list.firstVisibleItemScrollOffset)
    }

    @Test fun `первую строку вниз через соседей разной высоты`() {
        show(header = false)
        hold("a"); drag("a", by = 180, step = 6); release("a")
        assertEquals("bcad", first.take(4).joinToString(""))
        assertEquals(0 to 0, list.firstVisibleItemIndex to list.firstVisibleItemScrollOffset)
    }

    @Test fun `рывком и обратно`() {
        show(header = true)
        hold("b"); drag("b", by = 200, step = 40); drag("b", by = -280, step = 40)
        rule.mainClock.advanceTimeBy(500)
        release("b")
        assertEquals("bacd", first.take(4).joinToString(""))
    }

    @Test fun `у нижнего края список едет сам, строка остаётся под пальцем`() {
        show(header = true)
        hold("c"); drag("c", by = 260, step = 13, scrolls = true)
        val others = visible().filter { it != "c" }.associateWith(::top).toMutableMap()
        val held = top("c")
        repeat(160) {
            rule.mainClock.advanceTimeByFrame()
            check("c", others, held)
        }
        release("c")
        val slot = list.layoutInfo.visibleItemsInfo.first { it.key == "c" }
        assertTrue("место строки видно целиком", slot.offset + slot.size <= list.layoutInfo.viewportEndOffset)
        assertEquals("дошла до конца своей группы и не дальше", "c", first.last())
        assertEquals("чужая группа не тронута", listOf("x", "y", "z"), second)
        assertTrue(list.firstVisibleItemIndex > 0)
    }

    @Test fun `у верхнего края список едет сам до начала`() {
        show(header = false)
        rule.runOnUiThread { list.dispatchRawDelta(560f) }
        rule.mainClock.advanceTimeByFrame()
        val row = visible()[2]
        hold(row); drag(row, by = -230, step = 10, scrolls = true)
        val others = visible().filter { it != row }.associateWith(::top).toMutableMap()
        val held = top(row)
        repeat(120) {
            rule.mainClock.advanceTimeByFrame()
            check(row, others, held)
        }
        release(row)
        assertEquals(row, first.first())
        assertEquals("список в самом начале", 0 to 0, list.firstVisibleItemIndex to list.firstVisibleItemScrollOffset)
    }

    @Test fun `строку взяли у края и повели внутрь, список стоит`() {
        show(header = true)
        rule.runOnUiThread { list.dispatchRawDelta(200f) }
        rule.mainClock.advanceTimeByFrame()
        val place = list.firstVisibleItemIndex to list.firstVisibleItemScrollOffset
        val upper = visible()[1]
        assertTrue("строка у самого верха", top(upper) in 0f..71f)
        hold(upper); drag(upper, by = 54, step = 6)
        rule.mainClock.advanceTimeBy(500)
        assertEquals(place, list.firstVisibleItemIndex to list.firstVisibleItemScrollOffset)
        release(upper)

        saved = 0
        val lower = list.layoutInfo.visibleItemsInfo.last { it.offset + it.size <= list.layoutInfo.viewportEndOffset }.key.toString()
        assertTrue("строка у самого низа", top(lower) + height(lower) > 600 - 72)
        hold(lower); drag(lower, by = -54, step = 6)
        rule.mainClock.advanceTimeBy(500)
        assertEquals(place, list.firstVisibleItemIndex to list.firstVisibleItemScrollOffset)
        release(lower)
    }

    @Test fun `отпустили раньше, чем докрутилось, и список сам показал строку`() {
        show(header = true)
        hold("c"); drag("c", by = 260, step = 26, scrolls = true)
        rule.mainClock.advanceTimeBy(200)
        release("c")
        val slot = list.layoutInfo.visibleItemsInfo.first { it.key == "c" }
        assertTrue("место строки видно целиком", slot.offset + slot.size <= list.layoutInfo.viewportEndOffset)
    }

    @Test fun `мгновенный рывок через несколько строк за один кадр`() {
        show(header = false)
        hold("a")
        rule.onRoot().performTouchInput { moveBy(Offset(0f, 300f)); up() }
        rule.mainClock.advanceTimeBy(1_500)
        assertEquals("bcda", first.take(4).joinToString(""))
        assertEquals(list.layoutInfo.visibleItemsInfo.first { it.key == "a" }.offset.toFloat(), top("a"), 1f)
        assertEquals(0 to 0, list.firstVisibleItemIndex to list.firstVisibleItemScrollOffset)
    }

    @Test fun `обычное нажатие и прокрутка порядок не меняют`() {
        show(header = false)
        rule.onNodeWithTag("c").performTouchInput { down(center); repeat(10) { moveBy(Offset(0f, -20f)) }; up() }
        rule.mainClock.advanceTimeBy(1_000)
        assertEquals("abcdef", first.take(6).joinToString(""))
        assertTrue("список прокрутился", list.firstVisibleItemIndex + list.firstVisibleItemScrollOffset > 0)
        assertEquals(0, saved)
    }
}
