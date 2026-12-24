package app.exchequer.domain

import kotlin.math.abs

/** Неразрывный пробел: сумма не переносится на другую строку посередине. */
const val NBSP = '\u00A0'
private const val MINUS = '\u2212'

/** Форматы чисел из настроек. [point] = null: копейки не показываются, число округляется. */
enum class NumberStyle(val group: Char?, val point: Char?) {
    SPACE_WHOLE(NBSP, null),
    SPACE_COMMA(NBSP, ','),
    SPACE_DOT(NBSP, '.'),
    PLAIN_WHOLE(null, null),
    PLAIN_COMMA(null, ','),
    PLAIN_DOT(null, '.'),
    DOT_COMMA('.', ',');

    /** Знак дроби при вводе: в формате без копеек вводим через запятую. */
    val inputPoint: Char get() = point ?: ','

    /** Сумма в сотых долях. Копейки пишутся, только если они есть. */
    fun format(minor: Long, alwaysFraction: Boolean = false): String {
        val value = abs(minor)
        if (point == null) {
            val whole = (value + 50) / 100
            return sign(minor, whole != 0L) + grouped(whole)
        }
        val cents = value % 100
        val tail = if (cents != 0L || alwaysFraction) "$point${cents.toString().padStart(2, '0')}" else ""
        return sign(minor, value != 0L) + grouped(value / 100) + tail
    }

    fun grouped(whole: Long): String = grouped(whole.toString())

    fun grouped(digits: String): String =
        if (group == null) digits
        else digits.reversed().chunked(3).joinToString(group.toString()).reversed()

    private fun sign(minor: Long, visible: Boolean) = if (minor < 0 && visible) MINUS.toString() else ""

    companion object {
        val DEFAULT = SPACE_COMMA

        fun of(name: String?): NumberStyle = entries.firstOrNull { it.name == name } ?: DEFAULT
    }
}

/** Короткая запись для календаря и осей графика: 950, 1,2к, 35к, 1,4М. */
fun compact(minor: Long, point: Char = ','): String {
    val whole = (abs(minor) + 50) / 100
    val text = when {
        whole < 1_000 -> whole.toString()
        whole < 999_500 -> scaled(whole, 1_000, point) + "к"
        else -> scaled(whole, 1_000_000, point) + "М"
    }
    return if (minor < 0 && whole != 0L) "$MINUS$text" else text
}

private fun scaled(whole: Long, unit: Long, point: Char): String {
    if (whole >= unit * 10) return ((whole + unit / 2) / unit).toString()
    val tenths = (whole * 10 + unit / 2) / unit
    return if (tenths % 10 == 0L) (tenths / 10).toString() else "${tenths / 10}$point${tenths % 10}"
}
