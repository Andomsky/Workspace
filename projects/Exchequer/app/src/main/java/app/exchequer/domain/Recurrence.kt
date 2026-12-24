package app.exchequer.domain

import app.exchequer.data.Repeat
import java.time.LocalDate
import java.time.temporal.ChronoUnit

/**
 * Даты повторов. Каждая считается от [start], а не от предыдущей: иначе платёж 31-го числа
 * после февраля навсегда съехал бы на 28-е.
 */
class Recurrence(
    private val start: LocalDate,
    private val repeat: Repeat,
    private val customDays: Int = 1,
    private val end: LocalDate? = null,
) {
    private val step = customDays.coerceAtLeast(1).toLong()

    private fun occurrence(k: Long): LocalDate = when (repeat) {
        Repeat.NEVER -> start
        Repeat.DAY -> start.plusDays(k)
        Repeat.WEEK -> start.plusWeeks(k)
        Repeat.MONTH -> start.plusMonths(k)
        Repeat.YEAR -> start.plusYears(k)
        Repeat.CUSTOM -> start.plusDays(k * step)
    }

    private fun allowed(date: LocalDate) = end == null || date <= end

    /** Первая дата не раньше [date] или null, если повторы закончились. */
    fun onOrAfter(date: LocalDate): LocalDate? {
        if (date <= start) return start.takeIf(::allowed)
        if (repeat == Repeat.NEVER) return null
        var k = when (repeat) {
            Repeat.NEVER -> 0
            Repeat.DAY -> ChronoUnit.DAYS.between(start, date)
            Repeat.WEEK -> ChronoUnit.WEEKS.between(start, date)
            Repeat.MONTH -> ChronoUnit.MONTHS.between(start, date)
            Repeat.YEAR -> ChronoUnit.YEARS.between(start, date)
            Repeat.CUSTOM -> ChronoUnit.DAYS.between(start, date) / step
        }
        while (occurrence(k) < date) k++
        return occurrence(k).takeIf(::allowed)
    }

    fun after(date: LocalDate): LocalDate? = onOrAfter(date.plusDays(1))

    /** Все даты с [from] по [until] включительно. */
    fun between(from: LocalDate, until: LocalDate): List<LocalDate> = buildList {
        var next = onOrAfter(from)
        while (next != null && next <= until) {
            add(next)
            next = after(next)
        }
    }
}
