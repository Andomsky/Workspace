package app.exchequer.ui

import android.app.Application
import androidx.activity.ComponentActivity
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import app.exchequer.ui.parts.Appearance
import app.exchequer.ui.parts.CoversScreen
import app.exchequer.ui.parts.Curtain
import app.exchequer.ui.parts.LocalCurtain
import app.exchequer.ui.parts.appears
import app.exchequer.ui.parts.rememberAppearance
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** Анимация появления проигрывается каждый раз, когда объект снова показался, что бы его ни скрывало. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "w400dp-h600dp-mdpi", application = Application::class)
class AppearTest {
    @get:Rule val rule = createAndroidComposeRule<ComponentActivity>()
    private var data by mutableIntStateOf(1)
    private var sheet by mutableStateOf(false)
    private lateinit var seen: Appearance

    @Composable private fun Chart() {
        seen = rememberAppearance(data)
        Box(Modifier.fillMaxWidth().height(200.dp).appears(seen))
    }

    private fun show(screen: @Composable () -> Unit) {
        rule.mainClock.autoAdvance = false
        rule.setContent { CompositionLocalProvider(LocalCurtain provides Curtain()) { screen() } }
    }

    /** Меняет состояние и доносит это до Compose: часы в тесте стоят, сам он об этом не узнает. */
    private fun change(block: () -> Unit) {
        rule.runOnIdle(block)
        rule.waitForIdle()
    }

    private fun frames(n: Int) = List(n) { rule.mainClock.advanceTimeByFrame(); seen.progress }

    private fun plays(what: String) {
        val run = frames(45)
        assertTrue("$what: с самого начала, а не с готового: ${run.take(4)}", run.take(3).all { it < 0.2f })
        assertTrue("$what: без скачков", run.zipWithNext().all { (a, b) -> b >= a && b - a < 0.2f })
        assertEquals("$what: до конца", 1f, run.last(), 0f)
    }

    private fun rests(what: String) = assertTrue("$what: стоит на месте", frames(30).all { it == 1f })

    @Test fun `первое появление, новые данные и ничего лишнего`() {
        show { Chart() }
        plays("первый показ")
        rests("показанный")
        change { data = 2 }
        plays("новые данные")
    }

    @Test fun `прокрутили и вернулись, список с повторным созданием строк`() {
        val list = LazyListState()
        show { LazyColumn(state = list) { item { Chart() }; items(20) { Spacer(Modifier.fillMaxWidth().height(150.dp)) } } }
        plays("первый показ")
        change { list.dispatchRawDelta(190f) }
        rests("чуть видно у края")
        change { list.dispatchRawDelta(-190f) }
        rests("не скрывался совсем")
        change { list.dispatchRawDelta(1_500f) }
        frames(5)
        change { list.dispatchRawDelta(-1_500f) }
        plays("вернулся")
    }

    @Test fun `за краем экрана ждёт, пока его увидят`() {
        val scroll = ScrollState(0)
        show { Column(Modifier.verticalScroll(scroll)) { Spacer(Modifier.height(1_000.dp)); Chart(); Spacer(Modifier.height(1_000.dp)) } }
        assertTrue("пока не видно, не начинается", frames(30).all { it == 0f })
        change { scroll.dispatchRawDelta(440f) }
        assertTrue("показался только краешек", frames(30).all { it == 0f })
        change { scroll.dispatchRawDelta(160f) }
        plays("показался")
        change { scroll.dispatchRawDelta(800f) }
        frames(5)
        change { scroll.dispatchRawDelta(-800f) }
        plays("показался снова")
    }

    @Test fun `панель поверх экрана`() {
        show {
            Chart()
            if (sheet) CoversScreen()
        }
        plays("первый показ")
        change { sheet = true }
        rests("под панелью нарисован целиком")
        change { sheet = false }
        // Первый кадр график ещё такой, каким просвечивал из-под панели.
        frames(1)
        plays("панель закрыли")
    }

    @Test fun `свернули приложение и вернулись`() {
        show { Chart() }
        plays("первый показ")
        rule.activityRule.scenario.moveToState(Lifecycle.State.CREATED)
        rule.activityRule.scenario.moveToState(Lifecycle.State.RESUMED)
        plays("вернулись")
    }
}
