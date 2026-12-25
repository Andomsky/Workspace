package app.exchequer.domain

import app.exchequer.data.CategoryKind
import app.exchequer.data.OpType
import app.exchequer.data.Operation
import java.time.LocalDate

/** Условные категории «Погашение долгов» и «Переводы». В базе их нет, поэтому номера отрицательные. */
const val REPAID_GROUP = -1L
const val MOVED_GROUP = -2L

/** Доля категории в сумме периода вместе с её операциями (свежие сверху). */
data class CategorySum(val categoryId: Long, val sum: Long, val share: Double, val operations: List<Operation>)

/** Суммы одного дня: сколько потрачено и получено. */
data class DaySum(val date: LocalDate, val spent: Long, val earned: Long)

fun Operation.isOf(kind: CategoryKind): Boolean =
    if (kind == CategoryKind.EXPENSE) isSpending else type == OpType.INCOME

/** Движение денег по операции: пришли или ушли, сколько и к какой статье это отнести. */
data class Flow(val operation: Operation, val incoming: Boolean, val sum: Long, val group: Long)

/**
 * Операция глазами счёта [id]. Полученный перевод для него приход, отправленный расход.
 * null: денег этого счёта операция не касается, или это корректировка: она не приход и не расход.
 */
fun Operation.flow(id: Long): Flow? {
    val moved = if (type == OpType.REPAYMENT) REPAID_GROUP else MOVED_GROUP
    return when {
        type == OpType.ADJUSTMENT -> null
        isTransferLike && toAccountId == id -> Flow(this, true, credited, moved)
        accountId != id -> null
        isTransferLike -> Flow(this, false, amount, moved)
        else -> Flow(this, type == OpType.INCOME, amount, categoryId ?: 0)
    }
}

/** Статьи по убыванию суммы. */
fun byCategory(flows: List<Flow>): List<CategorySum> {
    val total = flows.sumOf { it.sum }
    return flows.groupBy { it.group }.map { (id, own) ->
        val sum = own.sumOf { it.sum }
        CategorySum(id, sum, if (total == 0L) 0.0 else sum.toDouble() / total, own.map { it.operation }.sortedWith(NEWEST_FIRST))
    }.sortedWith(compareByDescending<CategorySum> { it.sum }.thenBy { it.categoryId })
}

/** [group]: статья операции или null, если в сумму она не входит. */
fun byCategory(operations: List<Operation>, group: (Operation) -> Long?): List<CategorySum> =
    byCategory(operations.mapNotNull { operation -> group(operation)?.let { Flow(operation, operation.type == OpType.INCOME, operation.amount, it) } })

fun byCategory(operations: List<Operation>, kind: CategoryKind): List<CategorySum> =
    byCategory(operations) { if (it.isOf(kind)) it.categoryId else null }

fun byDay(operations: List<Operation>, isExpense: (Operation) -> Boolean = Operation::isSpending): Map<LocalDate, DaySum> =
    operations.groupBy { it.date }.mapValues { (date, ops) ->
        DaySum(
            date,
            spent = ops.filter(isExpense).sumOf { it.amount },
            earned = ops.filter { it.type == OpType.INCOME }.sumOf { it.amount },
        )
    }

/** Сначала поздние даты, внутри дня последние внесённые. */
val NEWEST_FIRST: Comparator<Operation> =
    compareByDescending<Operation> { it.date }.thenByDescending { it.id }
