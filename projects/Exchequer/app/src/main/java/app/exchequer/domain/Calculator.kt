package app.exchequer.domain

import java.math.BigDecimal
import java.math.MathContext
import java.math.RoundingMode

/**
 * Калькулятор без кнопки «=»: результат пересчитывается после каждого нажатия.
 * Умножение и деление выполняются раньше сложения и вычитания.
 *
 * [text] хранит выражение в простом виде: цифры, «,» и знаки + − × ÷. Всё вводится и стирается у курсора,
 * [cursor]: сколько знаков стоит перед ним.
 */
data class Calculator(val text: String = "", val cursor: Int = text.length) {
    private val before: String get() = text.take(cursor)
    private val after: String get() = text.drop(cursor)

    fun press(key: Char): Calculator = when (key) {
        in '0'..'9' -> if (text.length < MAX_LENGTH) digit(key) else this
        ',' -> comma()
        in OPERATORS -> if (text.length < MAX_LENGTH) operator(key) else this
        BACK -> back()
        else -> this
    }

    fun at(position: Int): Calculator = copy(cursor = position.coerceIn(0, text.length))

    private fun digit(key: Char): Calculator {
        val left = before.lastNumber()
        val right = after.firstNumber()
        if (',' in left) {
            // Копеек две. Если обе уже есть, новая цифра встаёт на место следующей.
            val full = left.substringAfter(',').length + right.length >= 2
            if (full && right.isEmpty()) return this
            return number(left + key, if (full) right.drop(1) else right)
        }
        val whole = left + right.substringBefore(',')
        return if (whole.length >= MAX_DIGITS) this else number(left + key, right)
    }

    private fun comma(): Calculator {
        val left = before.lastNumber()
        val right = after.firstNumber()
        return when {
            ',' in left -> this
            right.startsWith(',') -> at(cursor + 1)
            // Дробная часть вышла бы длиннее двух цифр, и лишние пропали бы.
            ',' in right || right.length > 2 -> this
            else -> number(left.ifEmpty { "0" } + ",", right)
        }
    }

    private fun operator(key: Char): Calculator = when {
        // Минус в начале нужен для отрицательного начального баланса.
        cursor == 0 -> if (key == '−' && (text.isEmpty() || text.first() !in OPERATORS)) Calculator("−$text", 1) else this
        before == "−" -> this
        before.last() in OPERATORS -> Calculator(before.dropLast(1) + key + after, cursor)
        after.isNotEmpty() && after.first() in OPERATORS -> before.trimEnd(',').let { Calculator(it + key + after.drop(1), it.length + 1) }
        else -> {
            // Знак посреди числа делит его на два.
            val head = before.trimEnd(',')
            val number = after.firstNumber()
            val (zero, rest) = tidy("", number)
            Calculator(head + key + zero + rest + after.drop(number.length), head.length + 1)
        }
    }

    /** Стирает знак перед курсором. Без знака действия два числа сливаются в одно. */
    private fun back(): Calculator {
        if (cursor == 0) return this
        val rest = Calculator(before.dropLast(1) + after, cursor - 1)
        val whole = rest.number(rest.before.lastNumber(), rest.after.firstNumber())
        // Начинаться выражение может только с числа или с минуса.
        return if (whole.text.isNotEmpty() && whole.text.first() in "+×÷") Calculator(whole.text.drop(1), 0) else whole
    }

    /** Заменяет число вокруг курсора на [left] и [right]: то, что до курсора, и то, что после. */
    private fun number(left: String, right: String): Calculator {
        val head = before.dropLast(before.lastNumber().length)
        val tail = after.drop(after.firstNumber().length)
        val (l, r) = tidy(left, right)
        return Calculator(head + l + r + tail, head.length + l.length)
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

    /**
     * Выражение на экране. [stops]: где в нём стоит курсор перед каждым знаком [Calculator.text], последнее место: после всех.
     * Пробелы между разрядами и вокруг знаков курсор перешагивает.
     */
    class Shown(val text: String, val stops: IntArray)

    fun shown(style: NumberStyle): Shown {
        val out = StringBuilder()
        val stops = IntArray(text.length + 1)
        var i = 0
        while (i < text.length) {
            stops[i] = out.length
            if (text[i] in OPERATORS) {
                if (i == 0) out.append(text[i]) else out.append(NBSP).append(text[i]).append(' ')
                i++
                continue
            }
            val number = text.drop(i).firstNumber()
            val shown = style.grouped(number.substringBefore(',')) + if (',' in number) "${style.inputPoint}${number.substringAfter(',')}" else ""
            // Место курсора: сразу за предыдущей цифрой, а разделитель разрядов остаётся справа от него.
            var k = i
            var place = out.length
            shown.forEachIndexed { at, c ->
                val sign = c.isDigit() || k - i == number.indexOf(',')
                if (sign && k < i + number.length) {
                    stops[k++] = place
                    place = out.length + at + 1
                }
            }
            out.append(shown)
            i += number.length
        }
        stops[text.length] = out.length
        return Shown(out.toString(), stops)
    }

    /** Выражение в выбранном формате чисел, с пробелами вокруг знаков. */
    fun display(style: NumberStyle): String = shown(style).text

    companion object {
        const val BACK = '⌫'
        const val OPERATORS = "+−×÷"
        private const val MAX_DIGITS = 11
        private const val MAX_LENGTH = 90
        private val LIMIT = BigDecimal("100000000000000") // триллион рублей в копейках

        /** Начать с готовой суммы, например при правке операции. */
        fun of(minor: Long): Calculator {
            if (minor == 0L) return Calculator()
            val value = BigDecimal.valueOf(minor, 2).stripTrailingZeros().toPlainString()
            return Calculator(value.replace('-', '−').replace('.', ','))
        }

        private fun String.lastNumber() = takeLastWhile { it !in OPERATORS }
        private fun String.firstNumber() = takeWhile { it !in OPERATORS }

        /**
         * Приводит число из двух частей вокруг курсора к виду, который можно ввести руками: одна запятая, две цифры
         * после неё, не больше одиннадцати до, без нулей впереди. Лишнее отпадает справа.
         */
        private fun tidy(left: String, right: String): Pair<String, String> {
            var l = left
            var r = if (',' in left) right.replace(",", "") else right
            while (l.length > 1 && l[0] == '0' && l[1] != ',') l = l.drop(1)
            if (l == "0" && r.isNotEmpty() && r[0] != ',') l = ""
            if (l.isEmpty()) {
                while (r.length > 1 && r[0] == '0' && r[1] != ',') r = r.drop(1)
                if (r.startsWith(',')) l = "0"
            }
            if (',' in l) return l to r.take((2 - l.substringAfter(',').length).coerceAtLeast(0))
            val whole = r.substringBefore(',').take((MAX_DIGITS - l.length).coerceAtLeast(0))
            return l to whole + if (',' in r) "," + r.substringAfter(',').take(2) else ""
        }
    }
}
