package app.exchequer.ui

import android.app.Application
import androidx.activity.ComponentActivity
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.room.Room
import androidx.test.core.app.ApplicationProvider
import app.exchequer.data.AppDatabase
import app.exchequer.data.Keys
import app.exchequer.data.Ledger
import app.exchequer.data.Repository
import com.github.takahirom.roborazzi.ExperimentalRoborazziApi
import com.github.takahirom.roborazzi.captureScreenRoboImage
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.cancel
import kotlinx.coroutines.runBlocking
import org.junit.After
import org.junit.Before
import org.junit.Rule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** Рисует экраны на демо-данных и складывает снимки в app/build/shots. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], qualifiers = "ru-rRU-w411dp-h891dp-420dpi", application = Application::class)
abstract class ShotTest {
    @get:Rule val rule = createAndroidComposeRule<ComponentActivity>()
    private val scope = CoroutineScope(Dispatchers.Default)
    private lateinit var db: AppDatabase
    protected lateinit var repo: Repository
    protected val visited = mutableListOf<Route>()

    private val fakeNav = object : Nav {
        override fun go(route: Route) { visited += route }
        override fun back() = Unit
        override fun leaveAdding() = Unit
    }

    @Before fun open() = runBlocking {
        db = Room.inMemoryDatabaseBuilder(ApplicationProvider.getApplicationContext(), AppDatabase::class.java).build()
        repo = Repository(db, scope, TODAY)
        repo.fillDemo()
    }

    @After fun close() {
        scope.cancel()
        db.close()
    }

    protected fun demo(): Ledger = runBlocking { Ledger(repo.snapshot(), TODAY) }
    protected fun prefs(vararg pairs: Pair<String, Any>) = runBlocking { pairs.forEach { (key, value) -> repo.set(key, value) } }
    protected fun dark() = prefs(Keys.THEME to "DARK")

    protected fun show(screen: @Composable () -> Unit) {
        val data = demo()
        rule.setContent { AppFrame(data, Actions(repo, scope)) { CompositionLocalProvider(LocalNav provides fakeNav) { Box(Modifier.fillMaxSize().background(Ui.colors.background)) { screen() } } } }
    }

    protected fun tap(text: String) {
        val node = rule.onAllNodes(hasText(text) or hasContentDescription(text)).onFirst()
        if (node.fetchSemanticsNode().parentHasScroll()) node.performScrollTo()
        node.performClick()
        rule.waitForIdle()
    }

    private fun androidx.compose.ui.semantics.SemanticsNode.parentHasScroll(): Boolean =
        generateSequence(parent) { it.parent }.any { SemanticsMatcher.keyIsDefined(SemanticsActions.ScrollBy).matches(it) }

    @OptIn(ExperimentalRoborazziApi::class)
    protected fun shot(name: String) {
        rule.waitForIdle()
        captureScreenRoboImage("build/shots/$name.png")
    }
}
