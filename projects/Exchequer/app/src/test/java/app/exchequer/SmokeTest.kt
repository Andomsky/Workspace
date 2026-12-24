package app.exchequer

import androidx.compose.material3.Text
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onRoot
import com.github.takahirom.roborazzi.captureRoboImage
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], qualifiers = "w411dp-h891dp-420dpi")
class SmokeTest {
    @get:Rule val rule = createComposeRule()

    @Test fun draws() {
        rule.setContent { Text("Проверка: 1 234,56 ₽") }
        rule.onRoot().captureRoboImage("build/shots/smoke.png")
    }
}
