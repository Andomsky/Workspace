package app.exchequer.data

import app.exchequer.domain.NumberStyle
import kotlinx.serialization.SerializationException
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.format.DateTimeFormatter

/** Текст ошибки показывается пользователю как есть. */
class BackupException(message: String) : Exception(message)

@Serializable
data class BackupFile(val app: String, val format: Int, val createdAt: String, val data: Tables)

object Backup {
    private const val APP = "Exchequer"
    /** 2: в правилах бюджета перерасход переносится отдельно от остатка. */
    private const val FORMAT = 2
    private val json = Json { ignoreUnknownKeys = true; encodeDefaults = true }

    const val MIME = "application/json"
    const val AUTO_PREFIX = "Exchequer-авто-"

    fun manualName(date: LocalDate) = "Exchequer-$date.json"
    fun autoName(date: LocalDate) = "$AUTO_PREFIX$date.json"

    fun write(tables: Tables, now: LocalDateTime = LocalDateTime.now()): String {
        val portable = tables.copy(settings = tables.settings.filter { it.key !in Keys.deviceOnly })
        return json.encodeToString(BackupFile(APP, FORMAT, now.withNano(0).toString(), portable))
    }

    /** Разбирает и проверяет копию до того, как она заменит текущие данные. */
    fun read(text: String): BackupFile {
        val file = try {
            json.decodeFromString<BackupFile>(text.removePrefix("\uFEFF"))
        } catch (e: SerializationException) {
            throw BackupException("Это не резервная копия Exchequer, или файл повреждён.")
        } catch (e: IllegalArgumentException) {
            throw BackupException("Это не резервная копия Exchequer, или файл повреждён.")
        } catch (e: java.time.DateTimeException) {
            throw BackupException("В копии есть неверная дата, файл повреждён.")
        }
        if (file.app != APP) throw BackupException("Это не резервная копия Exchequer.")
        if (file.format > FORMAT) throw BackupException("Копия сделана более новой версией приложения. Обновите Exchequer и повторите.")
        if (!file.data.isConsistent()) throw BackupException("В копии не хватает части данных, файл повреждён.")
        return if (file.format < 2) file.copy(data = file.data.splitCarry()) else file
    }

    /** До формата 2 один тумблер переносил и остаток, и перерасход, а включённый позже перенос забывал прошедшие дни. */
    private fun Tables.splitCarry() = copy(
        rules = rules.map { it.copy(carryDebt = it.carryOver) },
        settings = settings + Setting(Keys.RECOUNT_CARRY, "true"),
    )

    /** Все ссылки между таблицами должны вести на существующие записи. */
    private fun Tables.isConsistent(): Boolean {
        val accountIds = accounts.map { it.id }.toSet()
        val categoryIds = categories.map { it.id }.toSet()
        val budgetIds = budgets.map { it.id }.toSet()
        val ruleIds = rules.map { it.id }.toSet()
        fun account(id: Long?) = id == null || id in accountIds
        fun category(id: Long?) = id == null || id in categoryIds
        return categories.isNotEmpty() &&
            operations.all { account(it.accountId) && account(it.toAccountId) && category(it.categoryId) } &&
            scheduled.all { account(it.accountId) && account(it.toAccountId) && category(it.categoryId) } &&
            rules.all { it.budgetId in budgetIds && it.passTo.all { share -> share.budgetId == Share.SELF || share.budgetId in budgetIds } } &&
            budgets.all { budget -> rules.any { it.budgetId == budget.id } } &&
            links.all { it.ruleId in ruleIds && it.categoryId in categoryIds }
    }
}

/** Выгрузка операций в CSV, который русский Excel открывает двойным щелчком. */
object Csv {
    const val MIME = "text/csv"
    private const val BOM = '\uFEFF'
    private val DATE = DateTimeFormatter.ofPattern("dd.MM.yyyy")
    private val HEADER = listOf(
        "Дата", "Тип", "Категория", "Счёт", "Сумма", "Валюта",
        "Счёт зачисления", "Зачислено", "Валюта зачисления", "В счёт процентов", "Примечание",
    )

    fun name(date: LocalDate) = "Exchequer-операции-$date.csv"

    fun write(ledger: Ledger): String = buildString {
        append(BOM).append(HEADER.joinToString(";")).append("\r\n")
        for (op in ledger.operations) {
            val from = ledger.account(op.accountId)
            val to = ledger.account(op.toAccountId)
            val row = listOf(
                op.date.format(DATE), op.type.title, ledger.category(op.categoryId)?.name.orEmpty(),
                from?.name.orEmpty(), money(op.amount), from?.currency.orEmpty(),
                to?.name.orEmpty(), if (to != null) money(op.credited) else "", to?.currency.orEmpty(),
                if (op.interestPart != 0L) money(op.interestPart) else "", op.note,
            )
            append(row.joinToString(";", transform = ::quote)).append("\r\n")
        }
    }

    private fun money(minor: Long) = NumberStyle.PLAIN_COMMA.format(minor, alwaysFraction = true).replace('−', '-')

    private fun quote(text: String) =
        if (text.any { it == ';' || it == '"' || it == '\n' || it == '\r' }) "\"${text.replace("\"", "\"\"")}\"" else text
}

val OpType.title: String
    get() = when (this) {
        OpType.EXPENSE -> "Расход"
        OpType.INCOME -> "Доход"
        OpType.TRANSFER -> "Перевод"
        OpType.REPAYMENT -> "Погашение"
        OpType.INTEREST -> "Проценты"
        OpType.ADJUSTMENT -> "Корректировка"
    }
