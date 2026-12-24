package app.exchequer.domain

import app.exchequer.data.CategoryKind
import app.exchequer.data.OpType
import app.exchequer.data.Operation
import java.time.LocalDate

/** Условная категория «Погашение долгов». В базе её нет, поэтому номер отрицательный. */
const val REPAID_GROUP = -1L

/** Доля категории в сумме периода вместе с её операциями (свежие сверху). */
data class CategorySum(val categoryId: Long, val sum: Long, val share: Double, val operations: List<Operation>)

/** Суммы одного дня: сколько потрачено и получено. */
data class DaySum(val date: LocalDate, val spent: Long, val earned: Long)

fun Operation.isOf(kind: CategoryKind): Boolean =
    if (kind == CategoryKind.EXPENSE) isSpending else type == OpType.INCOME

/** Категории по убыванию суммы. [group]: категория операции или null, если в сумму она не входит. */
fun byCategory(operations: List<Operation>, group: (Operation) -> Long?): List<CategorySum> {
    val groups = operations.groupBy(group).filterKeys { it != null }
    val total = groups.values.sumOf { list -> list.sumOf { it.amount } }
    return groups.map { (id, ops) ->
        val sum = ops.sumOf { it.amount }
        CategorySum(id!!, sum, if (total == 0L) 0.0 else sum.toDouble() / total, ops.sortedWith(NEWEST_FIRST))
    }.sortedWith(compareByDescending<CategorySum> { it.sum }.thenBy { it.categoryId })
}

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
