package app.exchequer.domain

import app.exchequer.data.CategoryKind
import app.exchequer.data.OpType
import app.exchequer.data.Operation
import java.time.LocalDate

/** Доля категории в сумме периода вместе с её операциями (свежие сверху). */
data class CategorySum(val categoryId: Long, val sum: Long, val share: Double, val operations: List<Operation>)

/** Суммы одного дня: сколько потрачено и получено. */
data class DaySum(val date: LocalDate, val spent: Long, val earned: Long)

fun Operation.isOf(kind: CategoryKind): Boolean =
    if (kind == CategoryKind.EXPENSE) isSpending else type == OpType.INCOME

/** Категории по убыванию суммы. */
fun byCategory(operations: List<Operation>, kind: CategoryKind): List<CategorySum> {
    val own = operations.filter { it.isOf(kind) && it.categoryId != null }
    val total = own.sumOf { it.amount }
    return own.groupBy { it.categoryId!! }
        .map { (id, ops) ->
            val sum = ops.sumOf { it.amount }
            CategorySum(id, sum, if (total == 0L) 0.0 else sum.toDouble() / total, ops.sortedWith(NEWEST_FIRST))
        }
        .sortedWith(compareByDescending<CategorySum> { it.sum }.thenBy { it.categoryId })
}

fun byDay(operations: List<Operation>): Map<LocalDate, DaySum> =
    operations.groupBy { it.date }.mapValues { (date, ops) ->
        DaySum(
            date,
            spent = ops.filter { it.isSpending }.sumOf { it.amount },
            earned = ops.filter { it.type == OpType.INCOME }.sumOf { it.amount },
        )
    }

/** Погашения долгов из своих денег. Перевод с кредитки на кредит сюда не входит: это новый долг. */
fun repaid(operations: List<Operation>, isOwn: (Long) -> Boolean): Long =
    operations.filter { it.type == OpType.REPAYMENT && isOwn(it.accountId) }.sumOf { it.amount }

/** Сначала поздние даты, внутри дня последние внесённые. */
val NEWEST_FIRST: Comparator<Operation> =
    compareByDescending<Operation> { it.date }.thenByDescending { it.id }
