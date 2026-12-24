package app.exchequer.system

import android.annotation.SuppressLint
import android.os.Build
import android.service.quicksettings.Tile
import android.service.quicksettings.TileService

/** Плитка в шторке рядом с Wi-Fi и фонариком: открывает окно быстрого ввода. */
class QuickTile : TileService() {
    override fun onStartListening() {
        qsTile?.apply {
            state = Tile.STATE_INACTIVE
            updateTile()
        }
    }

    @SuppressLint("StartActivityAndCollapseDeprecated") // старый вызов нужен до Android 14
    override fun onClick() = unlockAndRun {
        if (Build.VERSION.SDK_INT >= 34) {
            startActivityAndCollapse(QuickAddActivity.intent(this, income = false))
        } else {
            @Suppress("DEPRECATION")
            startActivityAndCollapse(QuickAddActivity.plainIntent(this, income = false))
        }
    }
}
