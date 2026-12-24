package app.exchequer.ui.settings

import android.Manifest
import android.app.StatusBarManager
import android.appwidget.AppWidgetManager
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.graphics.drawable.Icon
import android.os.Build
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.annotation.RequiresApi
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.exchequer.R
import app.exchequer.data.Keys
import app.exchequer.system.Notices
import app.exchequer.system.QuickTile
import app.exchequer.system.TodaySpent
import app.exchequer.system.TodayWidget
import app.exchequer.system.spentToday
import app.exchequer.ui.Ui
import app.exchequer.ui.actions
import app.exchequer.ui.ledger
import app.exchequer.ui.nav
import app.exchequer.ui.parts.AskDialog
import app.exchequer.ui.parts.BackBar
import app.exchequer.ui.parts.FieldRow
import app.exchequer.ui.parts.FitText
import app.exchequer.ui.parts.Page
import app.exchequer.ui.parts.Panel
import app.exchequer.ui.parts.SectionTitle
import app.exchequer.ui.parts.SwitchRow

/** Быстрый ввод вне приложения: виджет, постоянное уведомление и плитка. */
@Composable
fun WidgetScreen() {
    val data = ledger
    val nav = nav
    val actions = actions
    val context = LocalContext.current
    var help by remember { mutableStateOf<Pair<String, String>?>(null) }
    val askPermission = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        if (granted) actions.set(Keys.SHADE, true)
        else help = "Уведомления запрещены" to "Разрешите уведомления для Exchequer в настройках телефона и включите переключатель ещё раз."
    }
    Page({ BackBar("Виджет", nav::back) }) {
        Column(Modifier.verticalScroll(rememberScrollState()).padding(horizontal = 16.dp)) {
            val today = data.spentToday()
            WidgetSample(today)
            Text(
                "«−» записывает расход, «+» доход. Открывается небольшое окно, само приложение запускать не нужно." +
                    if (today.repaid == null) "" else " Погашение долгов входит в сумму, мелкая строка показывает, сколько его было.",
                style = Ui.small, color = Ui.colors.soft, modifier = Modifier.padding(16.dp),
            )
            SectionTitle("Рабочий стол")
            Panel {
                FieldRow("Добавить виджет", icon = R.drawable.ic_widget, onClick = {
                    if (!pinWidget(context)) help = "Добавьте виджет вручную" to "Подержите палец на пустом месте рабочего стола, выберите «Виджеты» и найдите Exchequer."
                })
            }
            SectionTitle("Шторка")
            Panel {
                SwitchRow("Постоянное уведомление", data.prefs.shade && Notices.allowed(context), { on ->
                    when {
                        !on -> actions.set(Keys.SHADE, false)
                        Notices.allowed(context) -> actions.set(Keys.SHADE, true)
                        Build.VERSION.SDK_INT >= 33 -> askPermission.launch(Manifest.permission.POST_NOTIFICATIONS)
                        else -> context.startActivity(Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, context.packageName))
                    }
                }, hint = "Сумма за сегодня и кнопки + и −. Если смахнуть, вернётся при следующем входе")
            }
            Panel(Modifier.padding(top = 12.dp)) {
                FieldRow("Добавить плитку", icon = R.drawable.ic_plus, hint = "Кнопка рядом с Wi-Fi и фонариком", onClick = {
                    if (Build.VERSION.SDK_INT >= 33) addTile(context)
                    else help = "Добавьте плитку вручную" to "Опустите шторку до конца, нажмите карандаш и перетащите плитку Exchequer к остальным."
                })
            }
        }
    }
    help?.let { (title, text) -> AskDialog(title, text, yes = "Понятно", no = null, onYes = { help = null }, onNo = { help = null }) }
}

@Composable
private fun WidgetSample(today: TodaySpent) {
    Box(Modifier.fillMaxWidth().clip(RoundedCornerShape(24.dp)).background(Ui.colors.inset).padding(24.dp), contentAlignment = Alignment.Center) {
        Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(24.dp)).background(Ui.colors.card).padding(14.dp), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f).padding(start = 6.dp)) {
                Text("Сегодня", style = Ui.small, color = Ui.colors.soft)
                FitText(today.spent, Ui.title)
                today.repaid?.let { Text(stringResource(R.string.widget_repaid, it), style = Ui.tiny, color = Ui.colors.soft, maxLines = 1, overflow = TextOverflow.Ellipsis) }
            }
            SampleButton(R.drawable.ic_minus, Ui.colors.accentSoft, Ui.colors.accent)
            SampleButton(R.drawable.ic_plus, Ui.colors.accent, Ui.colors.onAccent)
        }
    }
}

@Composable
private fun SampleButton(icon: Int, back: Color, ink: Color) {
    Box(Modifier.padding(start = 8.dp).size(48.dp).clip(CircleShape).background(back), contentAlignment = Alignment.Center) {
        Icon(painterResource(icon), null, Modifier.size(24.dp), tint = ink)
    }
}

private fun pinWidget(context: Context): Boolean {
    val manager = AppWidgetManager.getInstance(context)
    return manager.isRequestPinAppWidgetSupported && manager.requestPinAppWidget(ComponentName(context, TodayWidget::class.java), null, null)
}

@RequiresApi(33)
private fun addTile(context: Context) {
    context.getSystemService(StatusBarManager::class.java).requestAddTileService(
        ComponentName(context, QuickTile::class.java), context.getString(R.string.tile), Icon.createWithResource(context, R.drawable.ic_stat), context.mainExecutor,
    ) { }
}
