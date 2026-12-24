package app.exchequer.domain

import java.math.BigDecimal
import java.math.MathContext
import java.math.RoundingMode

/**
 * Калькулятор без кнопки «=»: результат пересчитывается после каждого нажатия.
 * Умножение и деление выполняются раньше сложения и вычитания.
 *
 * [text] хранит выражение в простом виде: цифры, «,» и знаки + − × ÷.
 */
data class Calculator(val text: String = "") {

    fun press(key: Char): Calculator = when (key) {
        in '0'..'9' -> digit(key)
        ',' -> comma()
        in OPERATORS -> operator(key)
        BACK -> Calculator(text.dropLast(1))
        else -> this
    }

    private val lastNumber: String get() = text.takeLastWhile { it !in OPERATORS }

    private fun digit(key: Char): Calculator {
        val number = lastNumber
        val fraction = number.substringAfter(',', missingDelimiterValue = "")
        return when {
            number == "0" -> Calculator(text.dropLast(1) + key)
            ',' in number && fraction.length >= 2 -> this
            ',' !in number && number.length >= MAX_DIGITS -> this
            else -> Calculator(text + key)
        }
    }

    private fun comma(): Calculator = when {
        ',' in lastNumber -> this
        lastNumber.isEmpty() -> Calculator(text + "0,")
        else -> Calculator("$text,")
    }

    private fun operator(key: Char): Calculator = when {
        // Минус в начале нужен для отрицательного начального баланса.
        text.isEmpty() -> if (key == '−') Calculator("−") else this
        text == "−" -> this
        text.last() in OPERATORS -> Calculator(text.dropLast(1) + key)
        else -> Calculator(text.trimEnd(',') + key)
    }

    val hasOperation: Boolean get() = text.drop(1).any { it in OPERATORS }

    /**
     * Результат в сотых долях. null: вводить ещё нечего, деление на ноль
     * или число не помещается в разумные пределы.
     */
    val value: Long? get() {
        val source = text.trimEnd { it in OPERATORS || it == ',' }
        if (source.isEmpty()) return null
        val numbers = mutableListOf<BigDecimal>()
        val signs = mutableListOf<Char>()
        var i = 0
        while (i < source.length) {
            val start = i
            if (source[i] == '−' && start == 0) i++
            while (i < source.length && source[i] !in OPERATORS) i++
            val number = source.substring(start, i).replace('−', '-').replace(',', '.').trimEnd('.')
            numbers += number.toBigDecimalOrNull() ?: return null
            if (i < source.length) signs += source[i++]
        }
        // Первый проход: × и ÷, второй: + и −.
        var k = 0
        while (k < signs.size) {
            if (signs[k] == '×' || signs[k] == '÷') {
                val right = numbers.removeAt(k + 1)
                if (signs[k] == '÷' && right.signum() == 0) return null
                numbers[k] = if (signs[k] == '×') numbers[k].multiply(right) else numbers[k].divide(right, MathContext.DECIMAL64)
                signs.removeAt(k)
            } else {
                k++
            }
        }
        val total = signs.foldIndexed(numbers.first()) { n, sum, sign ->
            if (sign == '+') sum + numbers[n + 1] else sum - numbers[n + 1]
        }
        val minor = total.movePointRight(2).setScale(0, RoundingMode.HALF_UP)
        return if (minor.abs() > LIMIT) null else minor.toLong()
    }

    /** Выражение в выбранном формате чисел, с пробелами вокруг знаков. */
    fun display(style: NumberStyle): String = buildString {
        var number = ""
        fun flush() {
            if (number.isEmpty()) return
            val whole = number.substringBefore(',')
            append(style.grouped(whole))
            if (',' in number) append(style.inputPoint).append(number.substringAfter(','))
            number = ""
        }
        text.forEachIndexed { i, c ->
            if (c in OPERATORS) {
                flush()
                if (i == 0) append(c) else append(NBSP).append(c).append(' ')
            } else {
                number += c
            }
        }
        flush()
    }

    companion object {
        const val BACK = '⌫'
        const val OPERATORS = "+−×÷"
        private const val MAX_DIGITS = 11
        private val LIMIT = BigDecimal("100000000000000") // триллион рублей в копейках

        /** Начать с готовой суммы, например при правке операции. */
        fun of(minor: Long): Calculator {
            if (minor == 0L) return Calculator()
            val value = BigDecimal.valueOf(minor, 2).stripTrailingZeros().toPlainString()
            return Calculator(value.replace('-', '−').replace('.', ','))
        }
    }
}
