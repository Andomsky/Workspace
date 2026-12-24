package app.exchequer.domain

import java.time.DayOfWeek
import java.time.LocalDate
import java.time.YearMonth
import java.time.temporal.ChronoUnit
import java.time.temporal.TemporalAdjusters

/** Отрезок дат, оба конца входят. */
data class DateRange(val start: LocalDate, val end: LocalDate) {
    val days: Int get() = (ChronoUnit.DAYS.between(start, end) + 1).toInt()

    operator fun contains(date: LocalDate): Boolean = date in start..end

    fun intersect(other: DateRange): DateRange? {
        val from = maxOf(start, other.start)
        val to = minOf(end, other.end)
        return if (from <= to) DateRange(from, to) else null
    }

    fun dates(): Sequence<LocalDate> = generateSequence(start) { if (it < end) it.plusDays(1) else null }
}

/**
 * Расчётный период начинается в день [startDay] (1–31) каждого месяца. Если такого дня в месяце нет,
 * берётся последний. Заканчивается накануне следующего начала: для 31-го это 28.02–30.03.
 */
class Billing(val startDay: Int) {
    init {
        require(startDay in 1..31) { "Начало периода: от 1 до 31" }
    }

    private fun startIn(month: YearMonth): LocalDate = month.atDay(minOf(startDay, month.lengthOfMonth()))

    private fun of(month: YearMonth) = DateRange(startIn(month), startIn(month.plusMonths(1)).minusDays(1))

    private fun monthOf(date: LocalDate): YearMonth {
        val month = YearMonth.from(date)
        return if (date < startIn(month)) month.minusMonths(1) else month
    }

    fun containing(date: LocalDate): DateRange = of(monthOf(date))

    /** Период через [count] от того, в который попадает [date]. Отрицательное число: назад. */
    fun shifted(date: LocalDate, count: Int): DateRange = of(monthOf(date).plusMonths(count.toLong()))

    /** Сколько периодов между датами: 0, если обе в одном периоде. */
    fun between(from: LocalDate, to: LocalDate): Int =
        ChronoUnit.MONTHS.between(monthOf(from), monthOf(to)).toInt()
}

fun weekOf(date: LocalDate): DateRange {
    val monday = date.with(TemporalAdjusters.previousOrSame(DayOfWeek.MONDAY))
    return DateRange(monday, monday.plusDays(6))
}
