package app.exchequer.system

import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.res.Configuration
import android.os.Build
import android.view.View
import android.widget.RemoteViews
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import app.exchequer.R
import app.exchequer.app
import app.exchequer.data.Prefs
import app.exchequer.data.ThemeMode
import app.exchequer.ui.Palette
import app.exchequer.ui.palette

/** Виджет рабочего стола: сколько потрачено сегодня и кнопки «−» и «+». */
class TodayWidget : AppWidgetProvider() {
    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) {
        val pending = goAsync()
        context.app.launch {
            try {
                refreshSurfaces()
            } finally {
                pending.finish()
            }
        }
    }

    companion object {
        fun update(context: Context, today: TodaySpent, look: Look) {
            val views = RemoteViews(context.packageName, R.layout.widget_today).apply {
                setTextViewText(R.id.widget_sum, today.spent)
                setTextViewText(R.id.widget_note, context.getString(R.string.widget_repaid, today.repaid.orEmpty()))
                setViewVisibility(R.id.widget_note, if (today.repaid == null) View.GONE else View.VISIBLE)
                setOnClickPendingIntent(R.id.widget_text, Notices.openApp(context))
                setOnClickPendingIntent(R.id.widget_minus, QuickAddActivity.intent(context, income = false))
                setOnClickPendingIntent(R.id.widget_plus, QuickAddActivity.intent(context, income = true))
                paint(context, look, R.id.widget_back, FILL) { it.card }
                paint(context, look, R.id.widget_title, INK) { it.soft }
                paint(context, look, R.id.widget_sum, INK) { it.text }
                paint(context, look, R.id.widget_note, INK) { it.soft }
                paint(context, look, R.id.widget_minus_back, FILL) { it.accentSoft }
                paint(context, look, R.id.widget_minus_icon, FILL) { it.accent }
                paint(context, look, R.id.widget_plus_back, FILL) { it.accent }
                paint(context, look, R.id.widget_plus_icon, FILL) { it.onAccent }
            }
            AppWidgetManager.getInstance(context)?.updateAppWidget(ComponentName(context, TodayWidget::class.java), views)
        }

        private const val FILL = "setColorFilter"
        private const val INK = "setTextColor"

        /** С Android 12 рабочий стол сам меняет дневной цвет на ночной, раньше цвет выбирается при обновлении виджета. */
        private fun RemoteViews.paint(context: Context, look: Look, view: Int, method: String, pick: (Palette) -> Color) {
            if (Build.VERSION.SDK_INT >= 31) setColorInt(view, method, pick(look.day).toArgb(), pick(look.night).toArgb())
            else setInt(view, method, pick(look.now(context)).toArgb())
        }
    }
}

/** Цвета темы для того, что рисует не приложение, а телефон: виджета и уведомлений. */
class Look(val day: Palette, val night: Palette) {
    fun now(context: Context): Palette {
        val dark = context.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK == Configuration.UI_MODE_NIGHT_YES
        return if (dark) night else day
    }
}

val Prefs.look: Look get() = Look(palette(colorTheme, theme == ThemeMode.DARK), palette(colorTheme, theme != ThemeMode.LIGHT))
