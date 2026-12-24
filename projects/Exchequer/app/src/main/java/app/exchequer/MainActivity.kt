package app.exchequer

import android.content.Context
import android.graphics.Color
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.core.splashscreen.SplashScreen.Companion.installSplashScreen
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.exchequer.system.refreshSurfaces
import app.exchequer.ui.AppFrame
import app.exchequer.ui.AppRoot
import app.exchequer.ui.Ui
import app.exchequer.ui.inRussian

class MainActivity : ComponentActivity() {
    override fun attachBaseContext(base: Context) = super.attachBaseContext(base.inRussian())

    override fun onCreate(savedInstanceState: Bundle?) {
        installSplashScreen().setKeepOnScreenCondition { app.repository.ledger.value == null }
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            val data by app.repository.ledger.collectAsStateWithLifecycle()
            data?.let {
                AppFrame(it, app.actions) {
                    // Тема приложения может отличаться от темы телефона: значки в строке состояния следуют за ней.
                    val dark = Ui.colors.dark
                    LaunchedEffect(dark) {
                        val style = if (dark) SystemBarStyle.dark(Color.TRANSPARENT) else SystemBarStyle.light(Color.TRANSPARENT, Color.TRANSPARENT)
                        enableEdgeToEdge(style, style)
                    }
                    AppRoot()
                }
            }
        }
    }

    override fun onResume() {
        super.onResume()
        // Приложение могло пролежать открытым до следующего дня, а уведомление в шторке могли смахнуть.
        app.launch {
            newDay()
            refreshSurfaces()
        }
    }
}
