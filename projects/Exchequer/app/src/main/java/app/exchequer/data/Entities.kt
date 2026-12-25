package app.exchequer.data

import androidx.room.Entity
import androidx.room.Index
import androidx.room.PrimaryKey
import androidx.room.TypeConverter
import kotlinx.serialization.KSerializer
import kotlinx.serialization.Serializable
import kotlinx.serialization.descriptors.PrimitiveKind
import kotlinx.serialization.descriptors.PrimitiveSerialDescriptor
import kotlinx.serialization.encoding.Decoder
import kotlinx.serialization.encoding.Encoder
import java.time.LocalDate

/*
 * Все суммы хранятся целым числом сотых долей валюты (копейки, центы).
 * Счета, категории и бюджеты физически не удаляются, а уходят в архив:
 * на них ссылается история операций.
 */

@Serializable
enum class AccountType {
    CASH, DEBIT, CREDIT_CARD, LOAN, CUSTOM;

    /** Долг перед кем-то: кредитка или кредит. */
    val isLiability: Boolean get() = this == CREDIT_CARD || this == LOAN
}

@Serializable
@Entity(tableName = "accounts")
data class Account(
    @PrimaryKey(autoGenerate = true) val id: Long = 0,
    val type: AccountType,
    val name: String,
    val icon: String,
    val color: Int,
    val currency: String = "RUB",
    val note: String = "",
    /** Свои счета: начальный баланс. Кредитка и кредит: начальный долг (положительное число). */
    val initialBalance: Long = 0,
    /** Проценты, накопленные до начала учёта. */
    val initialInterest: Long = 0,
    val creditLimit: Long = 0,
    /** Полная сумма займа, нужна только для показа, сколько уже выплачено. */
    val loanAmount: Long = 0,
    /** Ставка кредита: справочная строка, приложение по ней ничего не начисляет. */
    val loanRate: String = "",
    val inTotalBalance: Boolean = true,
    val inAssets: Boolean = true,
    val inExpenses: Boolean = true,
    /** Платёж сначала гасит проценты (true) или только долг (false). null: ещё не спрашивали. */
    val interestFirst: Boolean? = null,
    val archived: Boolean = false,
    val sortOrder: Int = 0,
)

@Serializable
enum class CategoryKind { EXPENSE, INCOME }

@Serializable
@Entity(tableName = "categories")
data class Category(
    @PrimaryKey(autoGenerate = true) val id: Long = 0,
    val kind: CategoryKind,
    val name: String,
    val color: Int,
    val icon: String,
    /** Ключ стандартной категории. null: категорию создал пользователь. */
    val standardKey: String? = null,
    val archived: Boolean = false,
    val sortOrder: Int = 0,
)

@Serializable
enum class OpType {
    EXPENSE,
    INCOME,

    /** Между своими счетами: ни расход, ни доход. */
    TRANSFER,

    /** Перевод на кредитку или кредит. В сумму расходов не входит. */
    REPAYMENT,

    /** Начисленные проценты по долгу. Считаются расходом. */
    INTEREST,

    /** Сверка остатка. Меняет баланс, в расходы и бюджеты не входит. */
    ADJUSTMENT,
}

@Serializable
@Entity(
    tableName = "operations",
    indices = [Index("date"), Index("accountId"), Index("toAccountId"), Index("categoryId"), Index("parentId")],
)
data class Operation(
    @PrimaryKey(autoGenerate = true) val id: Long = 0,
    val type: OpType,
    @Serializable(LocalDateSerializer::class) val date: LocalDate,
    /** Всегда больше нуля. Исключение ADJUSTMENT: изменение баланса (для долга: изменение долга). */
    val amount: Long,
    val accountId: Long,
    val toAccountId: Long? = null,
    /** Сколько зачислено, если валюты счетов разные. null: столько же, сколько списано. */
    val toAmount: Long? = null,
    /** REPAYMENT: часть платежа, которая гасит проценты. ADJUSTMENT: изменение процентов. */
    val interestPart: Long = 0,
    val categoryId: Long? = null,
    val note: String = "",
    /** Из какой запланированной операции создана. */
    val scheduledId: Long? = null,
    /** У комиссии: перевод, за который её взяли. */
    val parentId: Long? = null,
) {
    val credited: Long get() = toAmount ?: amount
    val isSpending: Boolean get() = type == OpType.EXPENSE || type == OpType.INTEREST
    val isTransferLike: Boolean get() = type == OpType.TRANSFER || type == OpType.REPAYMENT
}

@Serializable
enum class Cycle { DAY, WEEK, MONTH, YEAR, CUSTOM }

@Serializable
@Entity(tableName = "budgets")
data class Budget(
    @PrimaryKey(autoGenerate = true) val id: Long = 0,
    val name: String,
    val note: String = "",
    val currency: String = "RUB",
    @Serializable(LocalDateSerializer::class) val startDate: LocalDate,
    @Serializable(LocalDateSerializer::class) val endDate: LocalDate? = null,
    val archived: Boolean = false,
    /** Когда бюджет удалили: с этого дня он больше не передаёт остатки. */
    @Serializable(LocalDateSerializer::class) val archivedAt: LocalDate? = null,
    val sortOrder: Int = 0,
)

/**
 * Условия бюджета, действующие с даты [validFrom]. При изменении лимита добавляется новая запись,
 * а прошлые периоды продолжают считаться по старой.
 */
@Serializable
@Entity(tableName = "budget_rules", indices = [Index("budgetId")])
data class BudgetRule(
    @PrimaryKey(autoGenerate = true) val id: Long = 0,
    val budgetId: Long,
    @Serializable(LocalDateSerializer::class) val validFrom: LocalDate,
    val active: Boolean = true,
    val amount: Long,
    val cycle: Cycle,
    val customDays: Int = 30,
    /** Остаток прибавляется к следующему витку. */
    val carryOver: Boolean = false,
    /** Перерасход вычитается из следующего витка. */
    val carryDebt: Boolean = false,
    /** Кому уходит остаток, когда виток закончился, сверху вниз. Вместе с [carryOver] среди них и сам бюджет: [Share.SELF]. */
    val passTo: List<Share> = emptyList(),
    /** Своего лимита нет: бюджет живёт только на остатках, которые передали другие. */
    val onlyReceived: Boolean = false,
    val allUnselected: Boolean = false,
) {
    val ownLimit: Long get() = if (onlyReceived) 0 else amount
}

/**
 * Доля остатка, которая уходит бюджету [budgetId]. [percent] = null: поровну со всеми остальными получателями.
 * [locked]: доля закреплена замком, ползунки других бюджетов её не сдвигают.
 */
@Serializable
data class Share(val budgetId: Long, val percent: Int? = null, val locked: Boolean = false) {
    companion object {
        /** Доля, которая остаётся в самом бюджете и переходит в его следующий виток. */
        const val SELF = 0L
    }
}

/** Связь «бюджет ↔ категория». [excluded]: категорию вручную убрали из «всех невыбранных». */
@Serializable
@Entity(tableName = "budget_categories", primaryKeys = ["ruleId", "categoryId"], indices = [Index("categoryId")])
data class BudgetCategory(
    val ruleId: Long,
    val categoryId: Long,
    val excluded: Boolean = false,
)

@Serializable
enum class Repeat { NEVER, DAY, WEEK, MONTH, YEAR, CUSTOM }

/** Шаблон будущей операции. До наступления [nextDate] ни на что не влияет. */
@Serializable
@Entity(tableName = "scheduled")
data class Scheduled(
    @PrimaryKey(autoGenerate = true) val id: Long = 0,
    /** EXPENSE, INCOME или TRANSFER. Погашение определяется по счёту получателя при исполнении. */
    val type: OpType,
    val amount: Long,
    val accountId: Long,
    val toAccountId: Long? = null,
    val toAmount: Long? = null,
    val commission: Long = 0,
    val categoryId: Long? = null,
    val note: String = "",
    val repeat: Repeat = Repeat.NEVER,
    val customDays: Int = 30,
    /** Точка отсчёта повторов: от неё, а не от прошлого раза, считаются все даты. */
    @Serializable(LocalDateSerializer::class) val startDate: LocalDate,
    /** Ближайшая дата исполнения. null: больше исполнять нечего. */
    @Serializable(LocalDateSerializer::class) val nextDate: LocalDate?,
    @Serializable(LocalDateSerializer::class) val endDate: LocalDate? = null,
    val active: Boolean = true,
)

/** Предупреждение, которое покажем при следующем входе: списание прошло, а денег не хватило. */
@Serializable
@Entity(tableName = "alerts")
data class Alert(
    @PrimaryKey(autoGenerate = true) val id: Long = 0,
    @Serializable(LocalDateSerializer::class) val date: LocalDate,
    val title: String,
)

@Serializable
@Entity(tableName = "settings")
data class Setting(@PrimaryKey val key: String, val value: String)

object LocalDateSerializer : KSerializer<LocalDate> {
    override val descriptor = PrimitiveSerialDescriptor("LocalDate", PrimitiveKind.STRING)
    override fun serialize(encoder: Encoder, value: LocalDate) = encoder.encodeString(value.toString())
    override fun deserialize(decoder: Decoder): LocalDate = LocalDate.parse(decoder.decodeString())
}

class Converters {
    @TypeConverter fun toDate(day: Long?): LocalDate? = day?.let(LocalDate::ofEpochDay)
    @TypeConverter fun fromDate(date: LocalDate?): Long? = date?.toEpochDay()

    /** «5:60!;8:40», где восклицательный знак это замок, а если поровну, просто «5;8». */
    @TypeConverter fun fromShares(shares: List<Share>): String =
        shares.joinToString(";") { "${it.budgetId}" + (it.percent?.let { p -> ":$p" } ?: "") + if (it.locked) "!" else "" }

    @TypeConverter fun toShares(text: String): List<Share> = text.split(';').filter { it.isNotEmpty() }.map {
        val share = it.removeSuffix("!")
        Share(share.substringBefore(':').toLong(), share.substringAfter(':', "").toIntOrNull(), locked = share != it)
    }
}
