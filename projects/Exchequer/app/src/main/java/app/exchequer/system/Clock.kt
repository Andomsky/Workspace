package app.exchequer.system

import android.app.AlarmManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import app.exchequer.app
import java.time.LocalDateTime
import java.time.LocalTime
import java.time.ZoneId

/**
 * Два ежедневных будильника: после полуночи исполняем запланированные операции, в 10:00 напоминаем о них.
 * Точность до минуты не нужна, поэтому особых разрешений они не требуют. Если телефон был выключен
 * или система отложила будильник, всё пропущенное выполнится при следующем входе в приложение.
 */
object Clock {
    const val MIDNIGHT = "app.exchequer.MIDNIGHT"
    const val MORNING = "app.exchequer.MORNING"
    val REMIND_AT: LocalTime = LocalTime.of(10, 0)
    private val times = mapOf(MIDNIGHT to LocalTime.of(0, 1), MORNING to REMIND_AT)

    fun schedule(context: Context) {
        val alarms = context.getSystemService(AlarmManager::class.java)
        for ((action, time) in times) {
            val now = LocalDateTime.now()
            val at = now.with(time).let { if (it > now) it else it.plusDays(1) }
            val intent = PendingIntent.getBroadcast(
                context, 0, Intent(context, ClockReceiver::class.java).setAction(action),
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )
            alarms.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at.atZone(ZoneId.systemDefault()).toInstant().toEpochMilli(), intent)
        }
    }
}

/** Будильники, перезагрузка, обновление приложения, смена даты и часового пояса. */
class ClockReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val pending = goAsync()
        Clock.schedule(context)
        context.app.launch {
            try {
                newDay()
                // Если в 10:00 телефон был выключен, напоминаем сразу после включения.
                if (intent.action == Clock.MORNING || LocalTime.now() >= Clock.REMIND_AT) Notices.remind(this, repository)
                refreshSurfaces()
            } finally {
                pending.finish()
            }
        }
    }
}
