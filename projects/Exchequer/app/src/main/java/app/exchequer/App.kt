package app.exchequer

import android.app.Application
import android.content.Context
import android.content.res.Configuration
import app.exchequer.data.AppDatabase
import app.exchequer.data.Repository
import app.exchequer.system.AutoBackup
import app.exchequer.system.Clock
import app.exchequer.system.Notices
import app.exchequer.system.drawSurfaces
import app.exchequer.system.spentToday
import app.exchequer.ui.Actions
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.distinctUntilChangedBy
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.launch
import java.time.LocalDate

class App : Application() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    lateinit var repository: Repository
        private set
    lateinit var actions: Actions
        private set

    override fun onCreate() {
        super.onCreate()
        repository = Repository(AppDatabase.open(this), scope)
        actions = Actions(repository, scope)
        Notices.createChannels(this)
        Clock.schedule(this)
        scope.launch {
            repository.prepare()
            newDay()
            // Виджет и уведомление в шторке обновляются, когда меняется то, что на них написано.
            repository.ledger.filterNotNull()
                .distinctUntilChangedBy { listOf(it.spentToday(), it.prefs.shade, it.prefs.colorTheme, it.prefs.theme) }
                .collect(::drawSurfaces)
        }
    }

    /** Телефон перешёл на тёмную тему или обратно: до Android 12 виджет сам этого не замечает. */
    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        repository.ledger.value?.let(::drawSurfaces)
    }

    /** Исполняет наступившие операции и делает автокопию. Безопасно вызывать сколько угодно раз в день. */
    suspend fun newDay() {
        val today = LocalDate.now()
        repository.setToday(today)
        repository.runDue(today)
        AutoBackup.runIfNeeded(this, repository, today)
    }

    fun launch(block: suspend App.() -> Unit) = scope.launch { block() }
}

val Context.app: App get() = applicationContext as App
