package app.exchequer.ui.operation

import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.setValue
import app.exchequer.data.Ledger
import app.exchequer.data.OpType
import app.exchequer.data.Operation
import app.exchequer.data.OperationDraft
import app.exchequer.data.Repeat
import app.exchequer.data.Scheduled
import app.exchequer.domain.Calculator
import app.exchequer.ui.plural
import java.time.LocalDate

/** Поля операции на экране: одни и те же у новой, исправляемой и запланированной. */
@Stable
class OperationForm(val type: OpType, date: LocalDate) {
    var sum by mutableStateOf(Calculator())
    var categoryId by mutableStateOf<Long?>(null)
    var accountId by mutableStateOf<Long?>(null)
    var targetId by mutableStateOf<Long?>(null)

    /** Сумма зачисления, если валюты счетов разные. */
    var credited by mutableStateOf(Calculator())
    var commission by mutableStateOf(0L)

    /** Доля процентов в погашении, исправленная вручную. null: считается по настройке счёта. */
    var interest by mutableStateOf<Long?>(null)
    var date by mutableStateOf(date)
    var note by mutableStateOf("")
    var repeat by mutableStateOf(Repeat.NEVER)
    var customDays by mutableStateOf(30)
    var endDate by mutableStateOf<LocalDate?>(null)

    val amount: Long get() = sum.value ?: 0
    val received: Long get() = credited.value ?: 0

    fun draft(id: Long, interestPart: Long, toAmount: Long?) = OperationDraft(
        id = id, type = type, date = date, amount = amount, accountId = accountId!!, toAccountId = targetId,
        toAmount = toAmount, interestPart = interestPart, commission = commission, categoryId = categoryId, note = note,
    )

    fun plan(toAmount: Long?) = Scheduled(
        type = type, amount = amount, accountId = accountId!!, toAccountId = targetId, toAmount = toAmount, commission = commission,
        categoryId = categoryId, note = note.trim(), repeat = repeat, customDays = customDays, startDate = date, nextDate = date, endDate = endDate,
    )

    companion object {
        fun of(operation: Operation, data: Ledger) = OperationForm(
            if (operation.type == OpType.REPAYMENT) OpType.TRANSFER else operation.type, operation.date,
        ).apply {
            sum = Calculator.of(operation.amount)
            categoryId = operation.categoryId
            accountId = operation.accountId
            targetId = operation.toAccountId
            operation.toAmount?.let { credited = Calculator.of(it) }
            commission = data.operations.firstOrNull { it.parentId == operation.id }?.amount ?: 0
            interest = operation.interestPart.takeIf { operation.type == OpType.REPAYMENT }
            note = operation.note
        }

        fun of(plan: Scheduled, today: LocalDate) = OperationForm(plan.type, plan.nextDate ?: maxOf(plan.startDate, today)).apply {
            sum = Calculator.of(plan.amount)
            categoryId = plan.categoryId
            accountId = plan.accountId
            targetId = plan.toAccountId
            plan.toAmount?.let { credited = Calculator.of(it) }
            commission = plan.commission
            note = plan.note
            repeat = plan.repeat
            customDays = plan.customDays
            endDate = plan.endDate
        }

        /** Чтобы введённое не пропало при повороте экрана или выгрузке приложения из памяти. */
        val Saver: Saver<OperationForm, Any> = listSaver(
            save = {
                listOf(
                    it.type.name, it.date.toString(), it.sum.text, it.categoryId, it.accountId, it.targetId, it.credited.text,
                    it.commission, it.interest, it.note, it.repeat.name, it.customDays, it.endDate?.toString(),
                )
            },
            restore = { v ->
                OperationForm(OpType.valueOf(v[0] as String), LocalDate.parse(v[1] as String)).apply {
                    sum = Calculator(v[2] as String)
                    categoryId = v[3] as Long?
                    accountId = v[4] as Long?
                    targetId = v[5] as Long?
                    credited = Calculator(v[6] as String)
                    commission = v[7] as Long
                    interest = v[8] as Long?
                    note = v[9] as String
                    repeat = Repeat.valueOf(v[10] as String)
                    customDays = v[11] as Int
                    endDate = (v[12] as String?)?.let(LocalDate::parse)
                }
            },
        )
    }
}

fun Repeat.text(days: Int): String = when (this) {
    Repeat.NEVER -> "Никогда"
    Repeat.DAY -> "Каждый день"
    Repeat.WEEK -> "Каждую неделю"
    Repeat.MONTH -> "Каждый месяц"
    Repeat.YEAR -> "Каждый год"
    Repeat.CUSTOM -> if (days % 10 == 1 && days % 100 != 11) "Каждый ${plural(days, "день", "дня", "дней")}" else "Каждые ${plural(days, "день", "дня", "дней")}"
}
