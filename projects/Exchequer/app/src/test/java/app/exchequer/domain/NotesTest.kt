package app.exchequer.domain

import app.exchequer.data.OpType
import app.exchequer.data.Operation
import org.junit.Assert.assertEquals
import org.junit.Test

class NotesTest {
    private fun noted(day: Int, note: String, category: Long = FOOD) = expense("$day.12.2026", 100, category).copy(note = note)
    private fun food(vararg operations: Operation) = Notes.frequent(operations.toList(), OpType.EXPENSE, FOOD)

    @Test fun `предлагается только то, что повторилось три раза`() {
        val twice = arrayOf(noted(1, "Рынок"), noted(2, "Рынок"))
        assertEquals(emptyList<String>(), food(*twice))
        assertEquals(listOf("Рынок"), food(*twice, noted(3, "Рынок")))
    }

    @Test fun `повторы считаются внутри категории и за всю историю`() {
        val operations = listOf(
            noted(1, "Рынок").copy(date = d("5.3.2021")), noted(2, "Рынок"), noted(3, "Рынок", CLOTHES), noted(4, "Рынок"),
        )
        assertEquals(listOf("Рынок"), Notes.frequent(operations, OpType.EXPENSE, FOOD))
        assertEquals(emptyList<String>(), Notes.frequent(operations, OpType.EXPENSE, CLOTHES))
    }

    @Test fun `регистр, пробелы и ё не мешают, пишется последний вариант`() {
        assertEquals(listOf("Мёд с рынка"), food(noted(1, "мед с рынка"), noted(2, "Мед  с рынка "), noted(3, "Мёд с рынка")))
    }

    @Test fun `сначала самые частые, при равенстве недавние`() {
        val operations = (1..3).map { noted(it, "Рынок") } + (4..6).map { noted(it, "Пекарня") } + (7..10).map { noted(it, "Доставка") }
        assertEquals(listOf("Доставка", "Пекарня", "Рынок"), food(*operations.toTypedArray()))
    }

    @Test fun `список сокращается по мере ввода`() {
        val all = listOf("Хлеб", "Хлеб бородинский", "Халва", "Молоко и хлеб")
        assertEquals(all, Notes.match(all, ""))
        assertEquals(listOf("Хлеб", "Хлеб бородинский", "Халва", "Молоко и хлеб"), Notes.match(all, "х"))
        assertEquals(listOf("Хлеб", "Хлеб бородинский", "Молоко и хлеб"), Notes.match(all, "ХЛ"))
        assertEquals(listOf("Хлеб бородинский"), Notes.match(all, "хлеб б"))
        assertEquals("середина слова не считается", emptyList<String>(), Notes.match(all, "леб"))
        assertEquals("набранное целиком не предлагается", listOf("Хлеб бородинский", "Молоко и хлеб"), Notes.match(all, "Хлеб "))
    }

    @Test fun `у переводов своя группа, подписи комиссий не считаются`() {
        val moves = (1..3).map { move("$it.12.2026", 10, CARD, CASH).copy(note = "Снял наличные") } +
            (1..3).map { noted(it, "Комиссия за перевод").copy(parentId = 5) }
        assertEquals(listOf("Снял наличные"), Notes.frequent(moves, OpType.TRANSFER, null))
        assertEquals(emptyList<String>(), food(*moves.toTypedArray()))
    }
}
