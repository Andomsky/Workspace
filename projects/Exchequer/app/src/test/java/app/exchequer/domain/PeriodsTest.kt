package app.exchequer.domain

import app.exchequer.data.Repeat
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class PeriodsTest {
    private fun range(from: String, to: String) = DateRange(d(from), d(to))

    @Test fun `по умолчанию с первого по последнее число`() {
        assertEquals(range("1.12.2026", "31.12.2026"), Billing(1).containing(d("24.12.2026")))
        assertEquals(range("1.2.2027", "28.2.2027"), Billing(1).containing(d("28.2.2027")))
    }

    @Test fun `период с 15 числа как в спецификации`() {
        assertEquals(range("15.6.2026", "14.7.2026"), Billing(15).containing(d("14.7.2026")))
        assertEquals(range("15.7.2026", "14.8.2026"), Billing(15).containing(d("15.7.2026")))
    }

    @Test fun `начало 31 числа в коротком месяце`() {
        assertEquals(range("28.2.2026", "30.3.2026"), Billing(31).containing(d("28.2.2026")))
        assertEquals(range("31.1.2026", "27.2.2026"), Billing(31).containing(d("27.2.2026")))
        assertEquals(range("29.2.2028", "30.3.2028"), Billing(31).containing(d("10.3.2028")))
    }

    @Test fun `сдвиг на соседние периоды`() {
        assertEquals(range("31.3.2026", "29.4.2026"), Billing(31).shifted(d("28.2.2026"), 1))
        assertEquals(range("31.12.2025", "30.1.2026"), Billing(31).shifted(d("28.2.2026"), -2))
        assertEquals(12, Billing(15).between(d("20.1.2026"), d("20.1.2027")))
        assertEquals(-1, Billing(15).between(d("20.1.2026"), d("14.1.2026")))
    }

    @Test fun `периоды идут подряд без дыр и наложений при любом начале`() {
        for (day in 1..31) {
            val billing = Billing(day)
            var period = billing.containing(d("1.1.2026"))
            repeat(60) {
                val next = billing.shifted(period.start, 1)
                assertEquals("начало $day", period.end.plusDays(1), next.start)
                period.dates().forEach { assertEquals(period, billing.containing(it)) }
                period = next
            }
        }
    }

    @Test fun `ежемесячный повтор 31 числа не съезжает после февраля`() {
        val dates = Recurrence(d("31.1.2026"), Repeat.MONTH).between(d("31.1.2026"), d("31.5.2026"))
        assertEquals(listOf("31.1.2026", "28.2.2026", "31.3.2026", "30.4.2026", "31.5.2026").map(::d), dates)
    }

    @Test fun `пропущенные даты подписки с 1 октября`() {
        val subscription = Recurrence(d("1.10.2026"), Repeat.MONTH)
        assertEquals(listOf("1.10.2026", "1.11.2026", "1.12.2026").map(::d), subscription.between(d("1.10.2026"), d("24.12.2026")))
        assertEquals(d("1.1.2027"), subscription.after(d("24.12.2026")))
    }

    @Test fun `повторы по дням, неделям, годам и свой период`() {
        assertEquals(d("25.12.2026"), Recurrence(d("1.12.2026"), Repeat.DAY).after(d("24.12.2026")))
        assertEquals(d("29.12.2026"), Recurrence(d("1.12.2026"), Repeat.WEEK).after(d("24.12.2026")))
        assertEquals(d("28.2.2027"), Recurrence(d("29.2.2024"), Repeat.YEAR).after(d("24.12.2026")))
        assertEquals(d("29.2.2028"), Recurrence(d("29.2.2024"), Repeat.YEAR).after(d("1.3.2027")))
        assertEquals(d("31.12.2026"), Recurrence(d("1.12.2026"), Repeat.CUSTOM, customDays = 10).after(d("24.12.2026")))
    }

    @Test fun `повтор заканчивается в указанную дату`() {
        val credit = Recurrence(d("10.1.2026"), Repeat.MONTH, end = d("10.3.2026"))
        assertEquals(3, credit.between(d("1.1.2026"), d("1.1.2030")).size)
        assertNull(credit.after(d("10.3.2026")))
        assertNull(Recurrence(d("1.1.2026"), Repeat.NEVER).after(d("1.1.2026")))
        assertEquals(d("1.1.2026"), Recurrence(d("1.1.2026"), Repeat.NEVER).onOrAfter(d("5.12.2025")))
    }
}
