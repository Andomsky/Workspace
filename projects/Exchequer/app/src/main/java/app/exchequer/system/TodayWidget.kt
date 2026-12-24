package app.exchequer.system

import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.widget.RemoteViews
import app.exchequer.R
import app.exchequer.app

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
        fun update(context: Context, spent: String) {
            val views = RemoteViews(context.packageName, R.layout.widget_today).apply {
                setTextViewText(R.id.widget_sum, spent)
                setOnClickPendingIntent(R.id.widget_text, Notices.openApp(context))
                setOnClickPendingIntent(R.id.widget_minus, QuickAddActivity.intent(context, income = false))
                setOnClickPendingIntent(R.id.widget_plus, QuickAddActivity.intent(context, income = true))
            }
            AppWidgetManager.getInstance(context)?.updateAppWidget(ComponentName(context, TodayWidget::class.java), views)
        }
    }
}
