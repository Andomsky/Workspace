package app.exchequer.system

import android.app.Activity
import android.content.ComponentName
import android.content.Context
import android.content.pm.PackageManager.COMPONENT_ENABLED_STATE_DEFAULT
import android.content.pm.PackageManager.COMPONENT_ENABLED_STATE_DISABLED
import android.content.pm.PackageManager.COMPONENT_ENABLED_STATE_ENABLED
import android.content.pm.PackageManager.DONT_KILL_APP
import android.os.Build
import androidx.annotation.ChecksSdkIntAtLeast
import androidx.annotation.DrawableRes
import androidx.annotation.StyleRes
import app.exchequer.R
import app.exchequer.data.ColorTheme
import app.exchequer.data.Prefs

/**
 * Значок приложения и заставка в цвете темы. Картинку готового значка Android менять не даёт, поэтому
 * в манифесте их шесть, по одному на тему, и включён всегда ровно один.
 */
object LauncherIcon {
    /**
     * На старых Android рабочий стол при такой смене теряет значок: проверено на 8. Проверенные версии начинаются
     * с 13, раньше неё значок всегда малахитовый и настройки для него нет.
     */
    @get:ChecksSdkIntAtLeast(api = Build.VERSION_CODES.TIRAMISU)
    val works: Boolean get() = Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU

    /** [name]: имя значка в манифесте, [icon]: его картинка, [splash]: тема заставки, 0: та, что в манифесте. */
    private class Look(val name: String, @param:DrawableRes val icon: Int, @param:StyleRes val splash: Int)

    private val ColorTheme.look: Look
        get() = when (this) {
            ColorTheme.MALACHITE -> Look("MainActivity", R.mipmap.ic_launcher, 0)
            ColorTheme.GARNET -> Look("icon.Garnet", R.mipmap.ic_launcher_garnet, R.style.Theme_Exchequer_Start_Garnet)
            ColorTheme.LAPIS -> Look("icon.Lapis", R.mipmap.ic_launcher_lapis, R.style.Theme_Exchequer_Start_Lapis)
            ColorTheme.AMBER -> Look("icon.Amber", R.mipmap.ic_launcher_amber, R.style.Theme_Exchequer_Start_Amber)
            ColorTheme.PORPHYRY -> Look("icon.Porphyry", R.mipmap.ic_launcher_porphyry, R.style.Theme_Exchequer_Start_Porphyry)
            ColorTheme.SANDSTONE -> Look("icon.Sandstone", R.mipmap.ic_launcher_sandstone, R.style.Theme_Exchequer_Start_Sandstone)
        }

    /** Какой значок нужен при этих настройках. */
    fun wanted(prefs: Prefs): ColorTheme = if (prefs.iconByTheme) prefs.colorTheme else ColorTheme.MALACHITE

    @DrawableRes
    fun picture(theme: ColorTheme): Int = theme.look.icon

    fun component(context: Context, theme: ColorTheme) = ComponentName(context.packageName, "app.exchequer.${theme.look.name}")

    /** Включает нужный значок. Вызывается, когда из приложения вышли: иначе он менялся бы с каждой примеренной темой. */
    fun follow(activity: Activity, prefs: Prefs) {
        if (!works) return
        val theme = wanted(prefs)
        // Сначала включается новый, потом гаснет старый: без единого значка приложение пропало бы с рабочего стола.
        ColorTheme.entries.sortedByDescending { it == theme }.forEach { activity.show(it, it == theme) }
        activity.splashScreen.setSplashScreenTheme(theme.look.splash)
    }

    private fun Context.show(theme: ColorTheme, on: Boolean) {
        val component = component(this, theme)
        val now = packageManager.getComponentEnabledSetting(component)
        // Пока значок не переключали, действует то, что записано в манифесте: там включён малахитовый.
        val shown = if (now == COMPONENT_ENABLED_STATE_DEFAULT) theme == ColorTheme.MALACHITE else now == COMPONENT_ENABLED_STATE_ENABLED
        if (shown == on) return
        val wanted = if (on) COMPONENT_ENABLED_STATE_ENABLED else COMPONENT_ENABLED_STATE_DISABLED
        packageManager.setComponentEnabledSetting(component, wanted, DONT_KILL_APP)
    }
}
