package app.exchequer.system

import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import app.exchequer.HomeActivity
import app.exchequer.data.ColorTheme
import app.exchequer.data.Keys
import app.exchequer.data.Prefs
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** На рабочем столе всегда ровно один значок, и он в цвете темы. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = android.app.Application::class)
class LauncherIconTest {
    private val activity: Activity = Robolectric.buildActivity(Activity::class.java).get()

    private fun prefs(vararg values: Pair<String, Any>) = Prefs(values.associate { it.first to it.second.toString() })

    /** Значки приложения, которые сейчас видит рабочий стол: имя, картинка и экран, который они открывают. */
    private fun shown(): List<Triple<String, Int, String?>> {
        val query = Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER).setPackage(activity.packageName)
        return activity.packageManager.queryIntentActivities(query, 0).map {
            Triple(it.activityInfo.name, it.activityInfo.iconResource, it.activityInfo.targetActivity)
        }
    }

    private fun only(theme: ColorTheme) = assertEquals(
        listOf(Triple(LauncherIcon.component(activity, theme).className, LauncherIcon.picture(theme), HomeActivity::class.java.name)), shown(),
    )

    @Test fun `до выбора темы виден прежний значок под прежним именем`() {
        only(ColorTheme.MALACHITE)
        assertEquals("app.exchequer.MainActivity", shown().single().first)
    }

    @Test fun `значок следует за темой в обе стороны`() {
        for (theme in ColorTheme.entries + ColorTheme.entries.reversed()) {
            LauncherIcon.follow(activity, prefs(Keys.COLOR_THEME to theme.name))
            only(theme)
        }
    }

    @Test fun `с выключенным тумблером значок зелёный при любой теме`() {
        LauncherIcon.follow(activity, prefs(Keys.COLOR_THEME to "GARNET"))
        only(ColorTheme.GARNET)
        LauncherIcon.follow(activity, prefs(Keys.COLOR_THEME to "GARNET", Keys.ICON_BY_THEME to false))
        only(ColorTheme.MALACHITE)
    }

    @Test fun `на теме по умолчанию телефон не дёргается`() {
        LauncherIcon.follow(activity, prefs())
        untouched()
    }

    @Test @Config(sdk = [26]) fun `на старых Android значок не меняется`() {
        assertEquals(false, LauncherIcon.works)
        LauncherIcon.follow(activity, prefs(Keys.COLOR_THEME to "GARNET"))
        untouched()
        only(ColorTheme.MALACHITE)
    }

    private fun untouched() {
        for (theme in ColorTheme.entries) {
            val state = activity.packageManager.getComponentEnabledSetting(LauncherIcon.component(activity, theme))
            assertEquals(theme.name, PackageManager.COMPONENT_ENABLED_STATE_DEFAULT, state)
        }
    }
}
