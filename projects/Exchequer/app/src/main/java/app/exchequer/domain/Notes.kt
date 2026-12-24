package app.exchequer.domain

import app.exchequer.data.OpType
import app.exchequer.data.Operation
import java.util.Locale

/**
 * Подсказки к примечанию: то, что уже писали к операциям той же категории
 * не меньше [MIN_REPEATS] раз за всю историю.
 */
object Notes {
    const val MIN_REPEATS = 3
    const val MAX_SHOWN = 6
    private val spaces = Regex("\\s+")
    private val ru = Locale.forLanguageTag("ru")

    /** Регистр, лишние пробелы и «ё» не делают примечание другим. */
    private fun normal(text: String) = text.trim().replace(spaces, " ").lowercase(ru).replace('ё', 'е')

    /** У переводов категории нет, поэтому все они одна группа. */
    private fun sameKind(operation: Operation, type: OpType, categoryId: Long?): Boolean =
        if (type == OpType.TRANSFER || type == OpType.REPAYMENT) operation.isTransferLike
        else operation.categoryId == categoryId && operation.type == type

    /** Все частые примечания группы: сначала самые частые, при равенстве недавние. Написание берётся последнее. */
    fun frequent(operations: List<Operation>, type: OpType, categoryId: Long?): List<String> =
        operations.asReversed().asSequence()
            // Комиссии подписывает само приложение, это не ввод пользователя.
            .filter { it.note.isNotBlank() && it.parentId == null && sameKind(it, type, categoryId) }
            .groupBy { normal(it.note) }
            .filterValues { it.size >= MIN_REPEATS }
            .map { (_, same) -> same.first() to same.size }
            .sortedWith(compareByDescending<Pair<Operation, Int>> { it.second }.then(compareBy(NEWEST_FIRST) { it.first }))
            .map { it.first.note.trim() }

    /**
     * Сужает список по мере ввода. Введённое ищется с начала примечания или любого его слова.
     * Полностью набранный вариант не предлагается: подсказывать уже нечего.
     */
    fun match(frequent: List<String>, typed: String): List<String> {
        val query = normal(typed)
        val fitting = if (query.isEmpty()) frequent else frequent
            .filter { " ${normal(it)}".contains(" $query") && normal(it) != query }
            .sortedByDescending { normal(it).startsWith(query) }
        return fitting.take(MAX_SHOWN)
    }
}
