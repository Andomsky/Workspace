package app.exchequer.ui

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.ui.Modifier
import app.exchequer.data.ColorTheme
import app.exchequer.data.Keys
import app.exchequer.ui.finance.FinanceScreen
import org.junit.Test

/** Главный экран в каждой теме: обе половины. */
class ThemeShots : ShotTest() {
    private fun one(theme: ColorTheme, dark: Boolean) {
        prefs(Keys.COLOR_THEME to theme.name, Keys.THEME to if (dark) "DARK" else "LIGHT")
        show { Column { Box(Modifier.weight(1f)) { FinanceScreen {} }; BottomBar(Route.Finance, nav) } }
        shot("theme-${theme.name.lowercase()}-${if (dark) "dark" else "light"}")
    }

    @Test fun malachiteDark() = one(ColorTheme.MALACHITE, dark = true)
    @Test fun malachiteLight() = one(ColorTheme.MALACHITE, dark = false)
    @Test fun garnetDark() = one(ColorTheme.GARNET, dark = true)
    @Test fun garnetLight() = one(ColorTheme.GARNET, dark = false)
    @Test fun lapisDark() = one(ColorTheme.LAPIS, dark = true)
    @Test fun lapisLight() = one(ColorTheme.LAPIS, dark = false)
    @Test fun amberDark() = one(ColorTheme.AMBER, dark = true)
    @Test fun amberLight() = one(ColorTheme.AMBER, dark = false)
    @Test fun porphyryDark() = one(ColorTheme.PORPHYRY, dark = true)
    @Test fun porphyryLight() = one(ColorTheme.PORPHYRY, dark = false)
    @Test fun sandstoneDark() = one(ColorTheme.SANDSTONE, dark = true)
    @Test fun sandstoneLight() = one(ColorTheme.SANDSTONE, dark = false)
}
