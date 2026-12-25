package app.exchequer.ui.finance

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.exchequer.R
import app.exchequer.data.CategoryKind
import app.exchequer.data.ChartKind
import app.exchequer.data.Currencies
import app.exchequer.data.Cycle
import app.exchequer.data.FinanceTab
import app.exchequer.data.Keys
import app.exchequer.data.Ledger
import app.exchequer.data.Operation
import app.exchequer.data.title
import app.exchequer.domain.BudgetView
import app.exchequer.domain.CategorySum
import app.exchequer.domain.DateRange
import app.exchequer.domain.MOVED_GROUP
import app.exchequer.domain.NEWEST_FIRST
import app.exchequer.domain.REPAID_GROUP
import app.exchequer.domain.byCategory
import app.exchequer.domain.isOf
import app.exchequer.ui.Dates
import app.exchequer.ui.Palette
import app.exchequer.ui.Route
import app.exchequer.ui.Ui
import app.exchequer.ui.accounts.AccountLine
import app.exchequer.ui.actions
import app.exchequer.ui.budgets.BudgetBadge
import app.exchequer.ui.budgets.heirNames
import app.exchequer.ui.ledger
import app.exchequer.ui.money
import app.exchequer.ui.nav
import app.exchequer.ui.parts.AppBar
import app.exchequer.ui.parts.Badge
import app.exchequer.ui.parts.CaptionAction
import app.exchequer.ui.parts.Columns
import app.exchequer.ui.parts.DayColumn
import app.exchequer.ui.parts.Divider
import app.exchequer.ui.parts.Donut
import app.exchequer.ui.parts.Empty
import app.exchequer.ui.parts.IconAction
import app.exchequer.ui.parts.Movable
import app.exchequer.ui.parts.MovedBadge
import app.exchequer.ui.parts.Panel
import app.exchequer.ui.parts.Progress
import app.exchequer.ui.parts.Pyramid
import app.exchequer.ui.parts.Reorder
import app.exchequer.ui.parts.RepaidBadge
import app.exchequer.ui.parts.Segments
import app.exchequer.ui.parts.Slice
import app.exchequer.ui.parts.SoftButton
import app.exchequer.ui.parts.UsageRing
import app.exchequer.ui.parts.holdToMove
import app.exchequer.ui.parts.percent
import app.exchequer.ui.parts.rememberReorder
import app.exchequer.ui.parts.swapped
import java.time.LocalDate

/** Главный экран: период, график и подробности под ним. */
@Composable
fun FinanceScreen(openMenu: () -> Unit) {
    val data = ledger
    val nav = nav
    val actions = actions
    var shift by rememberSaveable { mutableIntStateOf(0) }
    var kind by rememberSaveable { mutableStateOf(CategoryKind.EXPENSE) }
    var filterOpen by remember { mutableStateOf(false) }
    var hiddenAccounts by rememberSaveable { mutableStateOf(longArrayOf()) }
    var hiddenCategories by rememberSaveable { mutableStateOf(longArrayOf()) }

    val period = data.billing.shifted(data.today, shift)
    val currency = data.currency
    val all = remember(data, period, currency) { data.operationsIn(period, currency) }
    val shown = remember(all, hiddenAccounts, hiddenCategories) {
        all.filter { it.accountId !in hiddenAccounts && (if (data.isOwnRepayment(it)) REPAID_GROUP else it.categoryId ?: 0) !in hiddenCategories }
    }
    val sums = remember(shown, kind) { byCategory(shown) { data.groupOf(it, kind) } }
    val budgets = remember(data, period, currency) { data.engine.views(period).filter { it.budget.currency == currency } }
    val byBudgets = data.prefs.chartByBudgets && kind == CategoryKind.EXPENSE
    val filtered = hiddenAccounts.isNotEmpty() || hiddenCategories.isNotEmpty()
    val tab = data.prefs.financeTab
    // Дни всегда раскрыты. Свёрнутые вручную помнятся, пока не сменится вкладка, период или доходы с расходами.
    var closed by rememberSaveable(tab, kind, shift) { mutableStateOf(longArrayOf()) }
    val list = rememberLazyListState()
    // Порядок бюджетов меняется сразу под пальцем, а в базу пишется, когда карточку отпустили.
    val stored = budgets.map { it.budget.id }
    var order by remember(stored) { mutableStateOf(stored) }
    val reorder = rememberReorder(
        list, listOf(order.map(::budgetKey)),
        onMove = { a, b -> order = order.swapped(a, b, ::budgetKey) },
        onDone = { actions.act { reorderBudgets(order) } },
    )

    Column {
        AppBar(
            "Финансы",
            left = { IconAction(R.drawable.ic_menu, "Меню", openMenu) },
            right = { IconAction(R.drawable.ic_calendar, "Календарь списаний и начислений", { nav.go(Route.Calendar) }) },
        )
        LazyColumn(Modifier.weight(1f), list, PaddingValues(start = 16.dp, end = 16.dp, bottom = 24.dp)) {
            item(key = "period") {
                PeriodBar(shift, { shift = it })
                Row(Modifier.fillMaxWidth().padding(bottom = 10.dp), horizontalArrangement = Arrangement.Center) {
                    Text("Общий баланс  ", style = Ui.small, color = Ui.colors.soft)
                    if (data.totals.isEmpty()) Text("нет счетов", style = Ui.small, color = Ui.colors.text)
                    data.totals.forEachIndexed { i, total ->
                        if (i > 0) Text("  ·  ", style = Ui.small, color = Ui.colors.soft)
                        Text(money(total.balance, total.currency), style = Ui.small, color = if (total.balance < 0) Ui.colors.expense else Ui.colors.text)
                    }
                }
                if (data.currencies.size > 1) {
                    Segments(data.currencies.map { it to Currencies.symbol(it) }, currency, { actions.set(Keys.CURRENCY, it) }, Modifier.fillMaxWidth().padding(bottom = 10.dp))
                }
            }
            item(key = "chart") {
                Panel(padding = PaddingValues(top = 6.dp, bottom = 14.dp)) {
                    ChartHeader(kind, { kind = it }, byBudgets, filtered, { filterOpen = true })
                    val title = if (kind == CategoryKind.EXPENSE) "Расходы" else "Доходы"
                    Box(Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 8.dp), contentAlignment = Alignment.Center) {
                        when {
                            byBudgets -> BudgetRings(budgets)
                            sums.isEmpty() && data.prefs.chart != ChartKind.PIE ->
                                Empty(if (kind == CategoryKind.EXPENSE) "Расходов нет" else "Доходов нет", "За этот период по выбранным условиям ничего не записано.")
                            data.prefs.chart == ChartKind.PIE -> Donut(data.slices(sums, 7, Ui.colors), title, currency)
                            data.prefs.chart == ChartKind.PYRAMID -> Pyramid(data.slices(sums, 7, Ui.colors), title, currency)
                            else -> {
                                val colors = Ui.colors
                                Columns(remember(sums, period, colors) { data.dayColumns(sums, period, colors) }, title, currency)
                            }
                        }
                    }
                    if (kind == CategoryKind.EXPENSE && !byBudgets) {
                        // Эти траты войдут в сумму ещё раз, когда долг погасят. Без приписки сумма казалась бы ошибкой.
                        val onCredit = shown.filter { it.isSpending && !data.isOwn(it.accountId) }.sumOf { it.amount }
                        if (onCredit > 0) {
                            Divider(0.dp)
                            Row(Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 12.dp)) {
                                Icon(painterResource(R.drawable.ic_accounts), null, Modifier.padding(top = 2.dp).size(18.dp), tint = Ui.colors.soft)
                                Column(Modifier.weight(1f).padding(start = 10.dp)) {
                                    Row {
                                        Text("Из них в долг", Modifier.weight(1f), style = Ui.medium, color = Ui.colors.text)
                                        Text(money(onCredit, currency), style = Ui.medium, color = Ui.colors.text)
                                    }
                                    Text("Покупки в кредит и проценты: при погашении посчитаются ещё раз", style = Ui.tiny, color = Ui.colors.soft)
                                }
                            }
                        }
                    }
                }
            }
            item(key = "tabs") {
                Segments(
                    listOf(FinanceTab.BUDGETS to "Бюджеты", FinanceTab.CATEGORIES to "Категории", FinanceTab.DAYS to "Дни"),
                    tab, { actions.set(Keys.FINANCE_TAB, it.name) }, Modifier.fillMaxWidth().padding(vertical = 14.dp),
                )
            }
            when (tab) {
                FinanceTab.BUDGETS -> budgetRows(order.mapNotNull { id -> budgets.firstOrNull { it.budget.id == id } }, period, reorder)
                FinanceTab.CATEGORIES -> categoryRows(sums, currency, kind)
                FinanceTab.DAYS -> dayRows(shown, kind, currency, closed) { closed = closed.toggled(it) }
            }
        }
    }
    if (filterOpen) {
        FilterSheet(kind, hiddenAccounts.toSet(), hiddenCategories.toSet(), { hiddenAccounts = it.toLongArray() }, { hiddenCategories = it.toLongArray() }, { filterOpen = false })
    }
}

/** «Вид» слева, расходы или доходы по центру, «Настройки» справа. */
@Composable
private fun ChartHeader(kind: CategoryKind, onKind: (CategoryKind) -> Unit, byBudgets: Boolean, filtered: Boolean, onFilter: () -> Unit) {
    val actions = actions
    val prefs = ledger.prefs
    var views by remember { mutableStateOf(false) }
    var settings by remember { mutableStateOf(false) }
    Row(Modifier.fillMaxWidth().padding(horizontal = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        Box {
            CaptionAction(chartIcon(prefs.chart), "Вид", { views = true }, enabled = !byBudgets)
            DropdownMenu(views, { views = false }, containerColor = Ui.colors.card) {
                for ((value, text) in listOf(ChartKind.PIE to "Пирог", ChartKind.COLUMNS to "Столбики", ChartKind.PYRAMID to "Пирамидка")) {
                    MenuLine(text, chartIcon(value), value == prefs.chart) { actions.set(Keys.CHART, value.name); views = false }
                }
            }
        }
        Box(Modifier.weight(1f), contentAlignment = Alignment.Center) {
            Segments(listOf(CategoryKind.EXPENSE to "Расходы", CategoryKind.INCOME to "Доходы"), kind, onKind, compact = true)
        }
        Box {
            CaptionAction(R.drawable.ic_settings, "Настройки", { settings = true }, tint = if (filtered) Ui.colors.expense else Ui.colors.accent)
            DropdownMenu(settings, { settings = false }, containerColor = Ui.colors.card) {
                MenuLine(if (filtered) "Фильтры (включены)" else "Фильтры", R.drawable.ic_filter, false) { settings = false; onFilter() }
                MenuLine("По категориям", R.drawable.ic_pie, !prefs.chartByBudgets) { actions.set(Keys.CHART_BY_BUDGETS, false); settings = false }
                MenuLine("По бюджетам", R.drawable.ic_budget, prefs.chartByBudgets) { actions.set(Keys.CHART_BY_BUDGETS, true); settings = false }
            }
        }
    }
}

@Composable
private fun MenuLine(text: String, icon: Int, chosen: Boolean, onClick: () -> Unit) = DropdownMenuItem(
    text = { Text(text, style = if (chosen) Ui.strong else Ui.medium, color = Ui.colors.text) },
    onClick = onClick,
    leadingIcon = { Icon(painterResource(icon), null, Modifier.size(20.dp), tint = Ui.colors.accent) },
    trailingIcon = if (chosen) ({ Icon(painterResource(R.drawable.ic_check), "Выбрано", Modifier.size(18.dp), tint = Ui.colors.accent) }) else null,
)

private fun chartIcon(kind: ChartKind) = when (kind) {
    ChartKind.PIE -> R.drawable.ic_pie
    ChartKind.COLUMNS -> R.drawable.ic_columns
    ChartKind.PYRAMID -> R.drawable.ic_pyramid
}

/** Не больше [limit] частей: мелкие категории складываются в «Остальные». Погашение долгов и переводы видно всегда. */
fun Ledger.slices(sums: List<CategorySum>, limit: Int, colors: Palette): List<Slice> {
    val (special, own) = sums.partition { it.categoryId < 0 }
    val room = limit - special.size
    val head = if (own.size <= room) own else own.take(room - 1)
    val tail = own.drop(head.size)
    return (head + special).sortedByDescending { it.sum }.map { slice(it.categoryId, it.sum, colors) } +
        if (tail.isEmpty()) emptyList() else listOf(Slice("Остальные", colors.soft, tail.sumOf { it.sum }))
}

private fun Ledger.slice(categoryId: Long, sum: Long, colors: Palette): Slice {
    val color = when (categoryId) {
        REPAID_GROUP -> colors.repaid
        MOVED_GROUP -> colors.moved
        else -> Color(category(categoryId)?.color ?: 0xFF9A9087.toInt())
    }
    return Slice(groupTitle(categoryId), color, sum)
}

/** Название статьи: категории или условной, вроде «Переводов». */
fun Ledger.groupTitle(id: Long): String = when (id) {
    REPAID_GROUP -> AccountLine.REPAID.title
    MOVED_GROUP -> "Переводы"
    else -> category(id)?.title ?: "Без категории"
}

/** Порядок категорий внутри столбиков одинаковый: снизу самая затратная за весь период. */
private fun Ledger.dayColumns(sums: List<CategorySum>, period: DateRange, colors: Palette): List<DayColumn> {
    val byDate = sums.map { group -> group.categoryId to group.operations.groupBy { it.date }.mapValues { e -> e.value.sumOf { it.amount } } }
    return period.dates().map { date ->
        DayColumn(date, byDate.mapNotNull { (id, days) -> days[date]?.let { slice(id, it, colors) } })
    }.toList()
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun BudgetRings(views: List<BudgetView>) {
    val nav = nav
    if (views.isEmpty()) {
        Empty("Бюджетов пока нет", "Задайте лимит, и здесь появятся кольца: сколько из него уже потрачено.") {
            SoftButton("Создать бюджет", { nav.go(Route.EditBudget()) }, icon = R.drawable.ic_plus)
        }
        return
    }
    FlowRow(Modifier.fillMaxWidth(), maxItemsInEachRow = 3, horizontalArrangement = Arrangement.SpaceEvenly, verticalArrangement = Arrangement.spacedBy(8.dp)) {
        for (view in views) {
            val (spent, limit) = view.main(ledger.today)
            UsageRing(
                usage(spent, limit), view.budget.name, "${ledger.prefs.numberStyle.format(spent)} из ${money(limit, view.budget.currency)}",
                Modifier.width(108.dp),
            ) { nav.go(Route.EditBudget(view.budget.id)) }
        }
    }
}

/** Доля лимита. Если переносом лимит съеден до нуля, любой расход считается перерасходом. */
fun usage(spent: Long, limit: Long): Float = when {
    limit > 0 -> spent.toFloat() / limit
    spent > 0 || limit < 0 -> 1.01f
    else -> 0f
}

/** Главные числа бюджета: виток (день, неделя), пока он идёт, иначе весь расчётный период. */
fun BudgetView.main(today: LocalDate): Pair<Long, Long> =
    if (hasOwnCycle && today in cycle.range) cycle.spent to cycle.limit else periodSpent to periodLimit

/** День, неделя и свои N дней показываются отдельно от расчётного периода. */
private val BudgetView.hasOwnCycle: Boolean get() = rule.cycle == Cycle.DAY || rule.cycle == Cycle.WEEK || rule.cycle == Cycle.CUSTOM

private fun budgetKey(id: Long): Any = "budget-$id"

private fun LazyListScope.budgetRows(views: List<BudgetView>, period: DateRange, reorder: Reorder) {
    if (views.isEmpty()) {
        item(key = "no-budgets") {
            val nav = nav
            Panel {
                Empty("В этом периоде бюджетов нет", "Бюджет следит, чтобы расходы по выбранным категориям не вышли за лимит.") {
                    SoftButton("Создать бюджет", { nav.go(Route.EditBudget()) }, icon = R.drawable.ic_plus)
                }
            }
        }
        return
    }
    items(views, key = { budgetKey(it.budget.id) }) { view -> Movable(reorder, budgetKey(view.budget.id)) { BudgetCard(view, period, reorder) } }
}

@Composable
private fun BudgetCard(view: BudgetView, period: DateRange, reorder: Reorder) {
    val data = ledger
    val nav = nav
    val currency = view.budget.currency
    val style = data.prefs.numberStyle
    val (spent, limit) = view.main(data.today)
    val running = data.today in period
    val label = when {
        !view.hasOwnCycle || !running -> null
        view.rule.cycle == Cycle.DAY -> "Сегодня"
        view.rule.cycle == Cycle.WEEK -> "Эта неделя"
        else -> "${Dates.day(view.cycle.range.start)} – ${Dates.day(view.cycle.range.end)}"
    }
    Panel(Modifier.padding(bottom = 10.dp), PaddingValues(14.dp), Modifier.holdToMove(reorder, budgetKey(view.budget.id)), onClick = { nav.go(Route.EditBudget(view.budget.id)) }) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            BudgetBadge(view.categories, 48.dp)
            Column(Modifier.weight(1f).padding(horizontal = 12.dp)) {
                Text(view.budget.name, style = Ui.strong, color = Ui.colors.text, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text((if (label != null) "$label: " else "") + "${style.format(spent)} из ${money(limit, currency)}", style = Ui.body, color = Ui.colors.text)
            }
            Text(percent(usage(spent, limit).toDouble()), style = Ui.strong, color = if (spent > limit) Ui.colors.expense else Ui.colors.text)
        }
        Progress(usage(spent, limit), Modifier.padding(top = 10.dp))
        val heirs = data.heirNames(view.budget, view.rule)
        val only = heirs?.takeIf { view.rule.passTo.size == 1 }
        val notes = buildList {
            if (label != null) add("За период: ${style.format(view.periodSpent)} из ${money(view.periodLimit, currency)}")
            if (view.rule.cycle == Cycle.YEAR) add("За год: ${style.format(view.cycle.spent)} из ${money(view.cycle.limit, currency)}")
            if (view.cycle.carryIn != 0L) add("Перенос: ${money(view.cycle.carryIn, currency, plus = true)}")
            if (view.received > 0) add("Получено: ${money(view.received, currency, plus = true)}")
            if (view.passed > 0) add("Передано" + (if (only != null) " в «$only»" else "") + ": ${money(view.passed, currency)}")
            else if (heirs != null && running) add(if (only != null) "Остаток уйдёт в «$only»" else "Остаток уйдёт: $heirs")
        }
        if (notes.isNotEmpty()) Text(notes.joinToString("  ·  "), style = Ui.small, color = Ui.colors.soft, modifier = Modifier.padding(top = 8.dp))
    }
}

private fun LazyListScope.categoryRows(sums: List<CategorySum>, currency: String, kind: CategoryKind) {
    if (sums.isEmpty()) {
        item(key = "no-categories") { NothingYet(kind) }
        return
    }
    items(sums, key = { "category-${it.categoryId}" }) { CategoryBlock(it, currency, Modifier.animateItem()) }
}

/** Строка статьи, которая раскрывается в список операций. [seenFrom]: счёт, в карточке которого она стоит. [tone]: цвет суммы, если рядом и доходы, и расходы. */
@Composable
fun CategoryBlock(sum: CategorySum, currency: String, modifier: Modifier = Modifier, seenFrom: Long? = null, tone: Color? = null) {
    val data = ledger
    val category = data.category(sum.categoryId)
    var open by rememberSaveable(sum.categoryId) { mutableStateOf(false) }
    Panel(modifier.padding(bottom = 8.dp)) {
        Row(
            Modifier.fillMaxWidth().clickable { open = !open }.heightIn(min = 64.dp).padding(horizontal = 14.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            when (sum.categoryId) {
                REPAID_GROUP -> RepaidBadge(44.dp)
                MOVED_GROUP -> MovedBadge(44.dp)
                else -> Badge(category?.icon ?: "coins", category?.color ?: 0, 44.dp)
            }
            Column(Modifier.weight(1f).padding(horizontal = 12.dp)) {
                Text(data.groupTitle(sum.categoryId), style = Ui.medium, color = Ui.colors.text, maxLines = 2, overflow = TextOverflow.Ellipsis)
                val count = app.exchequer.ui.plural(sum.operations.size, "операция", "операции", "операций")
                Text(if (seenFrom != null) "$count  ·  ${percent(sum.share)}" else percent(sum.share), style = Ui.small, color = Ui.colors.soft)
            }
            Text(money(sum.sum, currency), style = Ui.tabular(Ui.strong), color = tone ?: Ui.colors.text)
            Expander(open)
        }
        AnimatedVisibility(open) {
            Column {
                for (operation in sum.operations) {
                    Divider(70.dp)
                    OperationRow(operation, showDate = true, showIcon = false, seenFrom = seenFrom, mixed = tone != null, indent = 70.dp)
                }
            }
        }
    }
}

@Composable
fun Expander(open: Boolean) {
    Spacer(Modifier.width(6.dp))
    Icon(painterResource(R.drawable.ic_down), if (open) "Свернуть" else "Развернуть", Modifier.size(18.dp).rotate(if (open) 180f else 0f), tint = Ui.colors.soft)
}

private fun LazyListScope.dayRows(operations: List<Operation>, kind: CategoryKind, currency: String, closed: LongArray, onToggle: (LocalDate) -> Unit) {
    // Переводы и корректировки видны вместе с расходами, но в сумму дня не входят.
    val days = operations.filter { it.isOf(kind) || (kind == CategoryKind.EXPENSE && !it.isSpending && !it.isOf(CategoryKind.INCOME)) }
        .groupBy { it.date }.toSortedMap(reverseOrder())
    if (days.isEmpty()) {
        item(key = "no-days") { NothingYet(kind) }
        return
    }
    items(days.entries.toList(), key = { "day-${it.key}" }) { (date, list) ->
        val data = ledger
        DayBlock(date, list, date.toEpochDay() !in closed, { onToggle(date) }, Modifier.animateItem()) {
            Text(money(list.filter { data.groupOf(it, kind) != null }.sumOf { it.amount }, currency), style = Ui.tabular(Ui.strong), color = Ui.colors.text)
        }
    }
}

/** Свернуть или развернуть день: список хранит только свёрнутые. */
fun LongArray.toggled(date: LocalDate): LongArray =
    date.toEpochDay().let { day -> if (day in this) filter { it != day }.toLongArray() else this + day }

/** День со всеми операциями. [sums]: итоги в заголовке справа. */
@Composable
fun DayBlock(
    date: LocalDate,
    operations: List<Operation>,
    open: Boolean,
    onToggle: () -> Unit,
    modifier: Modifier = Modifier,
    seenFrom: Long? = null,
    mixed: Boolean = false,
    sums: @Composable () -> Unit,
) {
    val data = ledger
    val sorted = remember(operations) { operations.sortedWith(NEWEST_FIRST) }
    Panel(modifier.padding(bottom = 8.dp)) {
        Row(
            Modifier.fillMaxWidth().clickable(onClick = onToggle).heightIn(min = 52.dp).padding(horizontal = 16.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(Dates.day(date, data.today), style = Ui.strong, color = Ui.colors.text)
            Text("  ${Dates.weekday(date)}", style = Ui.small, color = Ui.colors.soft, modifier = Modifier.weight(1f))
            sums()
            Expander(open)
        }
        AnimatedVisibility(open) {
            Column {
                for (operation in sorted) {
                    Divider(66.dp)
                    OperationRow(operation, seenFrom = seenFrom, mixed = mixed)
                }
            }
        }
    }
}

@Composable
private fun NothingYet(kind: CategoryKind) {
    val nav = nav
    val expense = kind == CategoryKind.EXPENSE
    Panel {
        Empty(if (expense) "Расходов пока нет" else "Доходов пока нет", "Нажмите «+», чтобы записать ${if (expense) "первый расход" else "первый доход"}.") {
            SoftButton(if (expense) "Записать расход" else "Записать доход", { nav.go(Route.Add(if (expense) 0 else 1)) }, icon = R.drawable.ic_plus)
        }
    }
}
