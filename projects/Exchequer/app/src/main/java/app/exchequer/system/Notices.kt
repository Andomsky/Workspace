package app.exchequer.system

import android.Manifest
import android.annotation.SuppressLint
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import androidx.compose.ui.graphics.toArgb
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import app.exchequer.App
import app.exchequer.HomeActivity
import app.exchequer.R
import app.exchequer.data.Keys
import app.exchequer.data.Ledger
import app.exchequer.data.OpType
import app.exchequer.data.Operation
import app.exchequer.data.Repository
import app.exchequer.data.Scheduled
import app.exchequer.ui.money
import java.time.LocalDate

/** Уведомления: напоминания о запланированных операциях и постоянное с кнопками + и −. */
object Notices {
    private const val PLANS = "plans"
    private const val QUICK = "quick"
    private const val ID_TOMORROW = 1
    private const val ID_TODAY = 2
    private const val ID_QUICK = 3

    fun createChannels(context: Context) {
        val manager = context.getSystemService(NotificationManager::class.java)
        manager.createNotificationChannels(
            listOf(
                NotificationChannel(PLANS, "Запланированные операции", NotificationManager.IMPORTANCE_DEFAULT),
                NotificationChannel(QUICK, "Быстрый ввод в шторке", NotificationManager.IMPORTANCE_LOW).apply { setShowBadge(false) },
            ),
        )
    }

    fun allowed(context: Context): Boolean =
        (Build.VERSION.SDK_INT < 33 || context.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED) &&
            NotificationManagerCompat.from(context).areNotificationsEnabled()

    /** Утром: что спишется завтра и что прошло сегодня. Не чаще раза в день. */
    suspend fun remind(context: Context, repository: Repository) {
        val data = Ledger(repository.snapshot(), LocalDate.now())
        val stamp = data.today.toString()
        if (!allowed(context) || data.prefs.lastReminder == stamp) return
        repository.set(Keys.LAST_REMINDER, stamp)
        val color = data.prefs.look.now(context).accent.toArgb()
        tomorrow(data)?.let { (title, lines) -> show(context, ID_TOMORROW, title, lines, color) }
        today(data)?.let { (title, lines) -> show(context, ID_TODAY, title, lines, color) }
    }

    fun tomorrow(data: Ledger): Pair<String, List<String>>? {
        val plans = data.scheduled.filter { it.active && it.nextDate == data.today.plusDays(1) }
        if (plans.isEmpty()) return null
        val title = plans.singleOrNull()?.let { "Завтра: ${data.titleOf(it)}, ${data.sum(it)}" } ?: "Завтра запланировано операций: ${plans.size}"
        return title to plans.map { plan ->
            val state = data.states[plan.accountId]
            val account = state?.account
            val have = if (state == null) 0 else if (state.account.type.isLiability) state.available else state.balance
            val short = plan.type != OpType.INCOME && account != null && (!account.type.isLiability || account.creditLimit > 0) && have < plan.amount
            val name = if (plans.size > 1) "${data.titleOf(plan)}, ${data.sum(plan)}. " else ""
            val rest = if (account == null) "" else "${account.name}: ${data.money(have, account.currency)}"
            name + rest + if (short) ", не хватает ${data.money(plan.amount - have, account!!.currency)}" else ""
        }
    }

    fun today(data: Ledger): Pair<String, List<String>>? {
        val done = data.operations.filter { it.date == data.today && it.scheduledId != null && it.parentId == null }
        if (done.isEmpty()) return null
        val lines = done.map { "${it.note.ifBlank { data.titleOf(it) }}: ${data.money(it.amount, data.currencyOf(it))}" }
        return "Сегодня по плану" to lines
    }

    private fun Ledger.sum(plan: Scheduled) = money(plan.amount, account(plan.accountId)?.currency ?: "RUB")

    @SuppressLint("MissingPermission") // разрешение проверено в allowed()
    private fun show(context: Context, id: Int, title: String, lines: List<String>, color: Int) {
        if (!allowed(context)) return
        val notice = NotificationCompat.Builder(context, PLANS)
            .setSmallIcon(R.drawable.ic_stat).setColor(color)
            .setContentTitle(title).setContentText(lines.first())
            .setStyle(NotificationCompat.BigTextStyle().bigText(lines.joinToString("\n")))
            .setContentIntent(openApp(context)).setAutoCancel(true).build()
        NotificationManagerCompat.from(context).notify(id, notice)
    }

    /** Постоянное уведомление для быстрого ввода. Если его смахнули, вернётся при следующем обновлении. */
    @SuppressLint("MissingPermission")
    fun showQuick(context: Context, today: TodaySpent, on: Boolean, look: Look) {
        val manager = NotificationManagerCompat.from(context)
        if (!on || !allowed(context)) {
            manager.cancel(ID_QUICK)
            return
        }
        val notice = NotificationCompat.Builder(context, QUICK)
            .setSmallIcon(R.drawable.ic_stat).setColor(look.now(context).accent.toArgb())
            .setContentTitle("Сегодня: ${today.spent}")
            .setContentText(today.repaid?.let { "В том числе погашение долгов $it" } ?: "Записать операцию")
            .setOngoing(true).setSilent(true).setShowWhen(false).setCategory(NotificationCompat.CATEGORY_STATUS)
            .setVisibility(NotificationCompat.VISIBILITY_PRIVATE)
            .setContentIntent(openApp(context))
            .addAction(0, "− Расход", QuickAddActivity.intent(context, income = false))
            .addAction(0, "+ Доход", QuickAddActivity.intent(context, income = true))
            .build()
        manager.notify(ID_QUICK, notice)
    }

    fun openApp(context: Context): PendingIntent = PendingIntent.getActivity(
        context, 0, Intent(context, HomeActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
        PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
    )
}

/** Расходы за сегодня для виджета и шторки. [repaid]: сколько из них ушло на погашение долгов, null: нисколько. */
data class TodaySpent(val spent: String, val repaid: String?)

/** Сумма та же, что за этот день на «Финансах». Валюты отдельно, выбранная на «Финансах» первой. */
fun Ledger.spentToday(): TodaySpent {
    val day = operations.asReversed().takeWhile { it.date >= today }.filter { it.date == today }
    fun text(always: Boolean, counts: (Operation) -> Boolean): String {
        val sums = day.filter(counts).groupBy { currencyOf(it) }.mapValues { e -> e.value.sumOf { it.amount } }
        return (listOf(currency) + currencies).distinct().filter { it in sums || (always && it == currency) }
            .joinToString(" · ") { money(sums[it] ?: 0, it) }
    }
    return TodaySpent(text(true, ::isExpense), text(false, ::isOwnRepayment).ifEmpty { null })
}

/** Перерисовывает виджет и уведомление: нужно после полуночи, когда сумма дня обнуляется. */
suspend fun App.refreshSurfaces() {
    val data = Ledger(repository.snapshot(), LocalDate.now())
    drawSurfaces(data)
}

fun App.drawSurfaces(data: Ledger) {
    val look = data.prefs.look
    TodayWidget.update(this, data.spentToday(), look)
    Notices.showQuick(this, data.spentToday(), data.prefs.shade, look)
}
