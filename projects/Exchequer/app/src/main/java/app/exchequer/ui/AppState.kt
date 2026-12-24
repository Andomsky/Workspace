package app.exchequer.ui

import androidx.compose.runtime.Composable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.staticCompositionLocalOf
import app.exchequer.data.Currencies
import app.exchequer.data.Ledger
import app.exchequer.data.Repository
import app.exchequer.domain.DateRange
import app.exchequer.domain.NBSP
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.util.Locale

/**
 * Запись изменений с экранов. Работает в области жизни приложения, а не экрана:
 * сохранение не оборвётся, если экран закрылся сразу после нажатия.
 */
@Stable
class Actions(val repository: Repository, private val scope: CoroutineScope) {
    fun act(block: suspend Repository.() -> Unit) {
        scope.launch { repository.block() }
    }

    fun set(key: String, value: Any) = act { set(key, value) }
}

val LocalActions = staticCompositionLocalOf<Actions> { error("Нет Actions") }
val LocalLedger = compositionLocalOf<Ledger> { error("Нет данных") }

val ledger: Ledger @Composable @ReadOnlyComposable get() = LocalLedger.current
val actions: Actions @Composable @ReadOnlyComposable get() = LocalActions.current

/** Сумма в формате из настроек со знаком валюты: «1 234,50 ₽». */
@Composable
@ReadOnlyComposable
fun money(minor: Long, currency: String, plus: Boolean = false): String = ledger.money(minor, currency, plus)

fun Ledger.money(minor: Long, currency: String, plus: Boolean = false): String {
    val sign = if (plus && minor > 0) "+" else ""
    return "$sign${prefs.numberStyle.format(minor)}$NBSP${Currencies.symbol(currency)}"
}

object Dates {
    val ru: Locale = Locale.forLanguageTag("ru")
    private val short = DateTimeFormatter.ofPattern("dd.MM.yy", ru)
    private val full = DateTimeFormatter.ofPattern("dd.MM.yyyy", ru)
    private val day = DateTimeFormatter.ofPattern("d MMMM", ru)
    private val dayYear = DateTimeFormatter.ofPattern("d MMMM yyyy", ru)
    private val weekday = DateTimeFormatter.ofPattern("EE", ru)
    private val month = DateTimeFormatter.ofPattern("LLLL yyyy", ru)
    private val monthShort = DateTimeFormatter.ofPattern("LLL", ru)

    fun full(date: LocalDate): String = date.format(full)
    fun range(range: DateRange): String = "${range.start.format(short)}—${range.end.format(short)}"
    fun rangeFull(range: DateRange): String = "${range.start.format(full)}–${range.end.format(full)}"
    fun weekday(date: LocalDate): String = date.format(weekday)
    fun month(date: LocalDate): String = date.format(month).replaceFirstChar { it.titlecase(ru) }
    fun monthShort(date: LocalDate): String = date.format(monthShort).trimEnd('.')
    fun day(date: LocalDate): String = date.format(day)

    /** Год пишется, только если он не текущий. */
    fun day(date: LocalDate, today: LocalDate): String = date.format(if (date.year == today.year) day else dayYear)

    /** «Сегодня», «Вчера» или «24.12.2026», как в редакторе операции. */
    fun relative(date: LocalDate, today: LocalDate): String = when (date) {
        today -> "Сегодня"
        today.minusDays(1) -> "Вчера"
        today.plusDays(1) -> "Завтра"
        else -> full(date)
    }
}

/** Склонение: 1 операция, 2 операции, 5 операций. */
fun plural(n: Int, one: String, few: String, many: String): String {
    val form = when {
        n % 100 in 11..14 -> many
        n % 10 == 1 -> one
        n % 10 in 2..4 -> few
        else -> many
    }
    return "$n$NBSP$form"
}
