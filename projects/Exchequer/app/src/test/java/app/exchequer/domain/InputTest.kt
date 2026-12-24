package app.exchequer.domain

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class InputTest {
    private fun calc(keys: String) = keys.fold(Calculator()) { c, key -> c.press(key) }
    private fun value(keys: String) = calc(keys).value

    @Test fun `умножение раньше сложения`() {
        assertEquals(14.rub, value("2+3×4"))
        assertEquals(7.rub, value("10−6÷2"))
        assertEquals(24.rub, value("2×3×4"))
        assertEquals(5.rub, value("20÷2÷2"))
    }

    @Test fun `копейки и округление`() {
        assertEquals(99_90L, value("99,9"))
        assertEquals(33_33L, value("100÷3"))
        assertEquals(66_67L, value("200÷3"))
        assertEquals(12_34L, value("12,345"))
        assertEquals(50L, value(",5"))
    }

    @Test fun `знак в конце не мешает результату`() {
        assertEquals(100.rub, value("100+"))
        assertEquals(100.rub, value("100,"))
        assertEquals("100−", calc("100+−").text)
        assertNull(value(""))
        assertNull(value("−"))
        assertNull(value("5÷0"))
    }

    @Test fun `ввод ограничен и ноль не дублируется`() {
        assertEquals("5", calc("005").text)
        assertEquals("0,05", calc("0,05").text)
        assertEquals("1,2", calc("1,,2").text)
        assertEquals(11, calc("1234567890123").text.length)
        assertNull(value("99999999999×99999999999"))
        assertEquals("12", calc("123⌫").text)
    }

    @Test fun `отрицательный баланс и правка готовой суммы`() {
        assertEquals((-500).rub, value("−500"))
        assertEquals("1500", Calculator.of(1_500.rub).text)
        assertEquals("99,9", Calculator.of(99_90).text)
        assertEquals("−0,05", Calculator.of(-5).text)
        assertEquals(-5L, Calculator.of(-5).value)
        assertEquals("", Calculator.of(0).text)
    }

    @Test fun `выражение показывается в выбранном формате`() {
        assertEquals("1${NBSP}200${NBSP}+ 350,5", calc("1200+350,5").display(NumberStyle.SPACE_COMMA))
        assertEquals("1.200${NBSP}× 3", calc("1200×3").display(NumberStyle.DOT_COMMA))
        assertEquals("−1200.5", calc("−1200,5").display(NumberStyle.PLAIN_DOT))
    }

    @Test fun `семь форматов из спецификации`() {
        val sum = 123456789L
        val expected = listOf("1 234 568", "1 234 567,89", "1 234 567.89", "1234568", "1234567,89", "1234567.89", "1.234.567,89")
        assertEquals(expected, NumberStyle.entries.map { it.format(sum).replace(NBSP, ' ') })
    }

    @Test fun `копейки видны, только если они есть`() {
        assertEquals("10${NBSP}000", NumberStyle.SPACE_COMMA.format(10_000.rub))
        assertEquals("−0,05", NumberStyle.SPACE_COMMA.format(-5))
        assertEquals("0", NumberStyle.SPACE_WHOLE.format(-5))
        assertEquals("−1", NumberStyle.SPACE_WHOLE.format(-50))
        assertEquals("100,00", NumberStyle.PLAIN_COMMA.format(100.rub, alwaysFraction = true))
    }

    @Test fun `короткая запись`() {
        assertEquals(listOf("950", "1,2к", "10к", "35к", "1М", "1,4М", "−2к"), listOf(950, 1_234, 9_999, 35_100, 999_700, 1_400_000, -2_000).map { compact(it.rub) })
    }
}
