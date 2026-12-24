package app.exchequer.data

/** Стандартная категория: к этому виду её возвращает кнопка сброса. */
data class StandardCategory(
    val key: String,
    val kind: CategoryKind,
    val name: String,
    val icon: String,
    val color: Int,
) {
    fun create(order: Int) = Category(kind = kind, name = name, color = color, icon = icon, standardKey = key, sortOrder = order)

    fun matches(category: Category) = category.name == name && category.icon == icon && category.color == color
}

object Standard {
    /** Сюда попадают начисленные проценты и комиссии за переводы, поэтому удалить её нельзя. */
    const val FEES = "fees"

    val categories: List<StandardCategory> = buildList {
        fun expense(key: String, name: String, icon: String, rgb: Int) =
            add(StandardCategory(key, CategoryKind.EXPENSE, name, icon, OPAQUE or rgb))

        fun income(key: String, name: String, icon: String, rgb: Int) =
            add(StandardCategory(key, CategoryKind.INCOME, name, icon, OPAQUE or rgb))

        expense("food", "Продукты", "basket", 0x7FA35B)
        expense("cafe", "Кафе", "coffee", 0xDE8F4B)
        expense("transport", "Транспорт", "bus", 0x5B8DB8)
        expense("car", "Автомобиль", "car", 0x6B79C4)
        expense("housing", "Жильё", "house", 0xD1A93A)
        expense("utilities", "Коммунальные услуги", "bulb", 0xE0B84C)
        expense("phone", "Связь и интернет", "wifi", 0x4FA0BF)
        expense("health", "Здоровье", "first_aid", 0xC75B4E)
        expense("beauty", "Красота", "lotus", 0xD48BB0)
        expense("clothes", "Одежда", "dress", 0xC9739B)
        expense("household", "Дом и быт", "armchair", 0xA66A4A)
        expense("fun", "Развлечения", "gamepad", 0x8E74B8)
        expense("sport", "Спорт", "dumbbell", 0x4E9A6B)
        expense("education", "Образование", "graduation", 0x4F9E97)
        expense("travel", "Путешествия", "plane", 0x3F8FA8)
        expense("gifts", "Подарки", "gift", 0xD9828A)
        expense("kids", "Дети", "baby", 0xE3A878)
        expense("pets", "Питомцы", "paw", 0x8C6B52)
        expense(FEES, "Проценты и комиссии", "bank", 0x7D8A8C)
        expense("other", "Прочее", "coins", 0x9A9087)

        income("salary", "Зарплата", "money_bag", 0x4E9A6B)
        income("side_job", "Подработка", "repair", 0x5B8DB8)
        income("gifts_in", "Подарки", "gift", 0xD9828A)
        income("refund", "Возврат средств", "receipt", 0x7D8A8C)
        income("deposit", "Проценты по вкладам", "growth", 0xD1A93A)
        income("other_in", "Прочее", "coins", 0x9A9087)
    }

    private val byKey = categories.associateBy { it.key }

    fun of(category: Category): StandardCategory? = category.standardKey?.let(byKey::get)

    /** Цвета для выбора, по порядку оттенков. */
    val palette: List<Int> = listOf(
        0xC75B4E, 0xE0705A, 0xDE8F4B, 0xE3A878, 0xE0B84C, 0xD1A93A, 0xA8B04A, 0x7FA35B, 0x4E9A6B, 0x3E7F6B,
        0x4F9E97, 0x4FA0BF, 0x3F8FA8, 0x5B8DB8, 0x4A6FA5, 0x6B79C4, 0x8E74B8, 0xB06FB5, 0xD48BB0, 0xC9739B,
        0xD9828A, 0xA6485A, 0xA66A4A, 0x8C6B52, 0x6B4F3A, 0xB79A7B, 0x9A9087, 0x7D8A8C, 0x5E6B5A, 0x4A4A4A,
    ).map { OPAQUE or it }

    private const val OPAQUE = 0xFF shl 24
}

/** Вид статуса в редакторе категорий: «(custom)», «(отредактировано)» или ничего. */
enum class CategoryStatus { STANDARD, EDITED, CUSTOM }

val Category.status: CategoryStatus
    get() {
        val standard = Standard.of(this) ?: return CategoryStatus.CUSTOM
        return if (standard.matches(this)) CategoryStatus.STANDARD else CategoryStatus.EDITED
    }

data class Currency(val code: String, val symbol: String, val title: String)

object Currencies {
    val all = listOf(
        Currency("RUB", "₽", "Российский рубль"),
        Currency("USD", "$", "Доллар США"),
        Currency("EUR", "€", "Евро"),
        Currency("CNY", "¥", "Китайский юань"),
        Currency("KZT", "₸", "Казахстанский тенге"),
        Currency("BYN", "Br", "Белорусский рубль"),
        Currency("UAH", "₴", "Украинская гривна"),
        Currency("KGS", "сом", "Киргизский сом"),
        Currency("UZS", "сум", "Узбекский сум"),
        Currency("AMD", "֏", "Армянский драм"),
        Currency("GEL", "₾", "Грузинский лари"),
        Currency("AZN", "₼", "Азербайджанский манат"),
        Currency("TRY", "₺", "Турецкая лира"),
        Currency("RSD", "дин.", "Сербский динар"),
        Currency("GBP", "£", "Фунт стерлингов"),
        Currency("CHF", "Fr", "Швейцарский франк"),
        Currency("AED", "AED", "Дирхам ОАЭ"),
        Currency("ILS", "₪", "Израильский шекель"),
        Currency("INR", "₹", "Индийская рупия"),
        Currency("THB", "฿", "Тайский бат"),
        Currency("VND", "₫", "Вьетнамский донг"),
        Currency("KRW", "₩", "Южнокорейская вона"),
        Currency("JPY", "JP¥", "Японская иена"),
        Currency("MNT", "₮", "Монгольский тугрик"),
    )

    private val byCode = all.associateBy { it.code }

    fun symbol(code: String): String = byCode[code]?.symbol ?: code
}
