package app.exchequer.domain

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.random.Random

/** Ввод и стирание посреди выражения. Черта в строках ниже показывает курсор. */
class CursorTest {
    private fun of(text: String) = Calculator(text.replace("|", ""), text.indexOf('|'))
    private fun Calculator.marked() = text.take(cursor) + "|" + text.drop(cursor)
    private fun edit(from: String, keys: String) = keys.fold(of(from)) { c, key -> c.press(key) }.marked()

    @Test fun `цифры вставляются и стираются у курсора`() {
        assertEquals("125|34", edit("12|34", "5"))
        assertEquals("1|34", edit("12|34", "⌫"))
        assertEquals("5|1200", edit("|1200", "5"))
        assertEquals("|1200", edit("|1200", "⌫"))
        assertEquals("1200+3|50", edit("1200+|50", "3"))
        assertEquals("1200|", edit("1200|", ""))
    }

    @Test fun `нули впереди не копятся`() {
        assertEquals("|500", edit("|500", "0"))
        assertEquals("|5", edit("1|005", "⌫"))
        assertEquals("7|,5", edit("0|,5", "7"))
        assertEquals("0|,5", edit("5|,5", "⌫"))
        assertEquals("7|,5", edit("5|,5", "⌫7"))
        assertEquals("8|", edit("0|", "8"))
    }

    @Test fun `копейки правятся на месте`() {
        assertEquals("12,5|4", edit("12,|34", "5"))
        assertEquals("12,50|", edit("12,|34", "50"))
        assertEquals("12,34|", edit("12,34|", "5"))
        assertEquals("123,|45", edit("123|45", ","))
        assertEquals("три цифры за запятой не помещаются", "12|345", edit("12|345", ","))
        assertEquals("запятая уже справа: курсор просто перешагивает", "12,|5", edit("12|,5", ","))
        assertEquals("вторая запятая не ставится", "1|2,5", edit("1|2,5", ","))
        assertEquals("0,|", edit("|", ","))
        assertEquals("12|50", edit("12,|50", "⌫"))
    }

    @Test fun `знак делит число, стёртый знак сливает два`() {
        assertEquals("12+|34", edit("12|34", "+"))
        assertEquals("10×|5", edit("10|05", "×"))
        assertEquals("12−|0,5", edit("12|,5", "−"))
        assertEquals("12×|34", edit("12+|34", "×"))
        assertEquals("знак перед другим знаком заменяет его", "12×|34", edit("12|+34", "×"))
        assertEquals("12|34", edit("12+|34", "⌫"))
        assertEquals("1,5|2", edit("1,5+|2,5", "⌫"))
        assertEquals("−|5", edit("|5", "−"))
        assertEquals("|5", edit("|5", "+×÷"))
        assertEquals("|−5", edit("|−5", "−"))
        assertEquals("|3", edit("5|×3", "⌫"))
        assertEquals("|−3", edit("5|−3", "⌫"))
    }

    @Test fun `пропуск на месте стёртого числа можно заполнить`() {
        val hole = of("12+5|×3").press(Calculator.BACK)
        assertEquals("12+|×3", hole.marked())
        assertEquals(null, hole.value)
        assertEquals(33.rub, hole.press('7').value)
        assertEquals("12−|×3", hole.press('−').marked())
    }

    @Test fun `место курсора на экране обходит пробелы и разделители`() {
        fun places(text: String, style: NumberStyle) = Calculator(text).shown(style).let { shown ->
            shown.stops.distinct().foldIndexed(shown.text) { i, line, at -> line.take(at + i) + "|" + line.drop(at + i) }.replace(NBSP, ' ')
        }
        assertEquals("|1|2| 3|4|5|,|6|", places("12345,6", NumberStyle.SPACE_COMMA))
        assertEquals("|1|.2|0|0| × |3|", places("1200×3", NumberStyle.DOT_COMMA))
        assertEquals("|−|1|2|.|5|", places("−12,5", NumberStyle.PLAIN_DOT))
        assertEquals("|5| + |", places("5+", NumberStyle.SPACE_COMMA))
        assertEquals("|", places("", NumberStyle.SPACE_COMMA))
    }

    /** Случайные нажатия и прыжки курсора: выражение всегда остаётся правильным, а курсор на своём месте. */
    @Test fun `двести тысяч случайных нажатий ничего не ломают`() {
        val random = Random(12)
        val keys = "0123456789,,+−×÷⌫⌫⌫"
        val number = "(0|[1-9]\\d{0,10})(,\\d{0,2})?"
        val whole = Regex("−?($number)?([+−×÷]($number)?)*")
        repeat(4_000) {
            var c = Calculator()
            repeat(50) {
                if (random.nextInt(4) == 0) c = c.at(random.nextInt(c.text.length + 1))
                val before = c
                val key = keys.random(random)
                c = c.press(key)
                assertTrue("«${before.marked()}» и $key дали «${c.marked()}»", c.text.matches(whole) && c.cursor in 0..c.text.length)
                c.value
                val shown = c.shown(NumberStyle.SPACE_COMMA)
                assertEquals("цифры и знаки на экране те же", c.text, shown.text.filter { it != NBSP && it != ' ' })
                assertTrue(shown.stops.toList().zipWithNext().all { (a, b) -> a < b } && shown.stops.last() == shown.text.length)
            }
        }
    }
}
