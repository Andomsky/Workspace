package app.exchequer.data

import app.exchequer.domain.NumberStyle
import java.time.LocalDate

enum class ThemeMode { SYSTEM, LIGHT, DARK }

/** Из чего будто бы сделаны иконки, одно на все темы. Бронза: их родная сепия. */
enum class IconMetal(val title: String) { BRONZE("Бронза"), SILVER("Серебро"), BRASS("Латунь") }

/** Цвета приложения. У каждой темы есть светлая и тёмная половина. */
enum class ColorTheme(val title: String) {
    MALACHITE("Малахит"),
    GARNET("Гранат"),
    LAPIS("Лазурит"),
    AMBER("Янтарь"),
    PORPHYRY("Порфир"),
    SANDSTONE("Песчаник"),
}

/** Стиль значков категорий: кольцо с окантовкой (Б) или перекрашенная иконка (В). */
enum class IconStyle { RING, TINTED }

enum class ChartKind { PIE, COLUMNS, PYRAMID }

enum class FinanceTab { BUDGETS, CATEGORIES, DAYS }

/** Отрезок графика на экране счетов. */
enum class ChartSpan { PERIOD, HALF_YEAR, YEAR }

object Keys {
    const val BILLING_DAY = "billing_day"
    const val NUMBER_STYLE = "number_style"
    const val THEME = "theme"
    const val COLOR_THEME = "color_theme"
    const val ICON_STYLE = "icon_style"
    const val ICON_METAL = "icon_metal"
    const val ICON_BY_THEME = "icon_by_theme"
    const val CURRENCY = "currency"
    const val CHART = "chart"
    const val CHART_BY_BUDGETS = "chart_by_budgets"
    const val FINANCE_TAB = "finance_tab"
    const val ACCOUNT_BY_DAYS = "account_by_days"
    const val CUSTOM_COLORS = "custom_colors"
    const val SHADE = "shade_notification"
    const val WIDGET_ACCOUNT = "widget_account"
    const val BACKUP_FOLDER = "backup_folder"
    const val LAST_AUTO_BACKUP = "last_auto_backup"
    const val STARTED = "started"
    const val LAST_REMINDER = "last_reminder"
    const val ASKED_NOTIFICATIONS = "asked_notifications"
    const val LINES_OFF = "accounts_chart_lines_off"
    const val CHART_ACCOUNTS_OFF = "accounts_chart_accounts_off"
    const val CHART_SPAN = "accounts_chart_span"

    /** Отметка, что данные достались от версии до 1.2: переносы нужно один раз пересчитать. */
    const val RECOUNT_CARRY = "recount_carry"

    /** Привязаны к конкретному телефону: в резервную копию не попадают. */
    val deviceOnly = setOf(BACKUP_FOLDER, LAST_AUTO_BACKUP, SHADE, LAST_REMINDER, ASKED_NOTIFICATIONS)
}

/** Настройки. В базе это пары «ключ — значение», здесь они разобраны с запасными значениями. */
data class Prefs(private val map: Map<String, String> = emptyMap()) {
    val billingDay: Int get() = map[Keys.BILLING_DAY]?.toIntOrNull()?.takeIf { it in 1..31 } ?: 1
    val numberStyle: NumberStyle get() = NumberStyle.of(map[Keys.NUMBER_STYLE])
    val theme: ThemeMode get() = pick(Keys.THEME, ThemeMode.SYSTEM)
    val colorTheme: ColorTheme get() = pick(Keys.COLOR_THEME, ColorTheme.MALACHITE)
    val iconMetal: IconMetal get() = pick(Keys.ICON_METAL, IconMetal.SILVER)
    val iconStyle: IconStyle get() = pick(Keys.ICON_STYLE, IconStyle.RING)

    /** Значок на рабочем столе и заставка берут цвет темы. */
    val iconByTheme: Boolean get() = map[Keys.ICON_BY_THEME] != "false"
    val currency: String get() = map[Keys.CURRENCY] ?: "RUB"
    val chart: ChartKind get() = pick(Keys.CHART, ChartKind.PIE)
    val chartByBudgets: Boolean get() = map[Keys.CHART_BY_BUDGETS] == "true"
    val financeTab: FinanceTab get() = pick(Keys.FINANCE_TAB, FinanceTab.CATEGORIES)
    val accountByDays: Boolean get() = map[Keys.ACCOUNT_BY_DAYS] == "true"
    val customColors: List<Int> get() = map[Keys.CUSTOM_COLORS].list().mapNotNull { it.toIntOrNull() }
    val shade: Boolean get() = map[Keys.SHADE] == "true"
    val widgetAccount: Long? get() = map[Keys.WIDGET_ACCOUNT]?.toLongOrNull()
    val backupFolder: String? get() = map[Keys.BACKUP_FOLDER]?.takeIf { it.isNotEmpty() }
    val lastAutoBackup: LocalDate? get() = map[Keys.LAST_AUTO_BACKUP]?.let { runCatching { LocalDate.parse(it) }.getOrNull() }
    val lastReminder: String? get() = map[Keys.LAST_REMINDER]
    val askedNotifications: Boolean get() = map[Keys.ASKED_NOTIFICATIONS] == "true"
    val started: Boolean get() = map[Keys.STARTED] == "true"
    val linesOff: Set<String> get() = map[Keys.LINES_OFF].list().toSet()
    val chartAccountsOff: Set<Long> get() = map[Keys.CHART_ACCOUNTS_OFF].list().mapNotNull { it.toLongOrNull() }.toSet()
    val chartSpan: ChartSpan get() = pick(Keys.CHART_SPAN, ChartSpan.PERIOD)

    private inline fun <reified T : Enum<T>> pick(key: String, default: T): T =
        enumValues<T>().firstOrNull { it.name == map[key] } ?: default

    private fun String?.list() = orEmpty().split(';').filter { it.isNotBlank() }
}
