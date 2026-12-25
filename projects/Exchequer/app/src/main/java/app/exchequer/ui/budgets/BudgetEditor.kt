package app.exchequer.ui.budgets

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyHorizontalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.background
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.exchequer.R
import app.exchequer.data.Budget
import app.exchequer.data.BudgetRule
import app.exchequer.data.Category
import app.exchequer.data.CategoryKind
import app.exchequer.data.Currencies
import app.exchequer.data.Cycle
import app.exchequer.data.Ledger
import app.exchequer.data.title
import app.exchequer.domain.effectOf
import app.exchequer.domain.sharedWith
import app.exchequer.ui.Dates
import app.exchequer.ui.Ui
import app.exchequer.ui.actions
import app.exchequer.ui.ledger
import app.exchequer.ui.money
import app.exchequer.ui.nav
import app.exchequer.ui.operation.DaysRow
import app.exchequer.ui.parts.AmountSheet
import app.exchequer.ui.parts.AppBar
import app.exchequer.ui.parts.AskDialog
import app.exchequer.ui.parts.Badge
import app.exchequer.ui.parts.CardShape
import app.exchequer.ui.parts.ChoiceSheet
import app.exchequer.ui.parts.DateDialog
import app.exchequer.ui.parts.Divider
import app.exchequer.ui.parts.FieldRow
import app.exchequer.ui.parts.FitText
import app.exchequer.ui.parts.InputRow
import app.exchequer.ui.parts.Page
import app.exchequer.ui.parts.Panel
import app.exchequer.ui.parts.SectionTitle
import app.exchequer.ui.parts.SwitchRow
import app.exchequer.ui.parts.TextAction
import app.exchequer.ui.parts.recordSaver
import app.exchequer.ui.parts.rememberCloseGuard
import app.exchequer.ui.parts.withFont

/** Создание и правка бюджета. [id] = 0: новый. */
@Composable
fun BudgetEditor(id: Long) {
    val data = ledger
    val nav = nav
    val actions = actions
    val plan = data.engine.plans.firstOrNull { it.budget.id == id }
    val terms = plan?.rules?.last()
    val budgetBefore = remember { plan?.budget ?: Budget(name = "", currency = data.currency, startDate = data.period.start) }
    val ruleBefore = remember {
        // Получатели остатка в нынешнем порядке бюджетов: при равных долях копейки идут верхнему.
        val order = data.engine.plans.map { it.budget.id }
        terms?.rule?.let { it.copy(passTo = it.passTo.sortedBy { share -> order.indexOf(share.budgetId) }) }
            ?: BudgetRule(budgetId = 0, validFrom = data.today, amount = 0, cycle = Cycle.MONTH)
    }
    val includedBefore = remember { terms?.included.orEmpty() }
    val excludedBefore = remember { terms?.excluded.orEmpty() }

    var budget by rememberSaveable(stateSaver = recordSaver<Budget>()) { mutableStateOf(budgetBefore) }
    var rule by rememberSaveable(stateSaver = recordSaver<BudgetRule>()) { mutableStateOf(ruleBefore) }
    var includedIds by rememberSaveable { mutableStateOf(includedBefore.toLongArray()) }
    var excludedIds by rememberSaveable { mutableStateOf(excludedBefore.toLongArray()) }
    val included = includedIds.toSet()
    val excluded = excludedIds.toSet()

    var editSum by remember { mutableStateOf(false) }
    var pickCycle by remember { mutableStateOf(false) }
    var pickStart by remember { mutableStateOf(false) }
    var pickEnd by remember { mutableStateOf(false) }
    var pickCurrency by remember { mutableStateOf(false) }
    var pickReceivers by remember { mutableStateOf(false) }
    var nobody by remember { mutableStateOf(false) }
    var deleting by remember { mutableStateOf(false) }

    // Категории без бюджета на сегодня, не считая этого: их и подхватывает тумблер.
    val free = remember(data, id) { data.engine.unassigned(data.today, except = id.takeIf { it != 0L }) }
    val finished = budget.endDate?.let { it < data.today } == true
    val ready = budget.name.isNotBlank() && (rule.amount > 0 || rule.onlyReceived) && (included.isNotEmpty() || rule.allUnselected)
    val changed = budget != budgetBefore || rule != ruleBefore || included != includedBefore || excluded != excludedBefore

    fun save() {
        val clean = budget.copy(name = budget.name.trim(), note = budget.note.trim())
        actions.act { saveBudget(clean, rule, included, if (rule.allUnselected) excluded - included else emptySet(), data.billing) }
        nav.back()
    }

    val close = rememberCloseGuard(changed, ready, ::save, nav::back)

    val receivers = remember(data, id, budget.currency) { data.engine.receivers(id, budget.currency) }
    val givers = remember(data, id) { if (id == 0L) emptyList() else data.engine.givers(id) }
    val giverNames = givers.joinToString { "«${it.budget.name}»" }

    /** Нажатие по категории: выбрать, снять или убрать из автоматически подхваченных. */
    fun toggle(category: Category) {
        val c = category.id
        when {
            c in included -> {
                includedIds = (included - c).toLongArray()
                if (rule.allUnselected) excludedIds = (excluded + c).toLongArray()
            }
            rule.allUnselected && c in free && c !in excluded -> excludedIds = (excluded + c).toLongArray()
            rule.allUnselected && c in excluded && c in free -> excludedIds = (excluded - c).toLongArray()
            else -> {
                includedIds = (included + c).toLongArray()
                excludedIds = (excluded - c).toLongArray()
            }
        }
    }

    Page({
        AppBar(
            if (id == 0L) "Новый бюджет" else "Бюджет",
            left = { TextAction("Отмена", close) },
            right = { TextAction("Сохранить", ::save, enabled = ready) },
        )
    }) {
        Column(Modifier.verticalScroll(rememberScrollState()).padding(horizontal = 16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            if (rule.onlyReceived) {
                val got = remember(data, id) { plan?.let { data.engine.view(it, data.period) }?.cycle?.let { it.carryIn + it.received } ?: 0 }
                Panel(padding = PaddingValues(16.dp)) {
                    Text("Сейчас накоплено из остатков", style = Ui.small, color = Ui.colors.soft)
                    FitText(money(got, budget.currency), Ui.hero, color = if (got == 0L) Ui.colors.soft else Ui.colors.text)
                    Text("Своего лимита нет, расходы бюджета ещё не вычтены", style = Ui.tiny, color = Ui.colors.soft)
                }
            } else {
                Panel(padding = PaddingValues(16.dp), onClick = { editSum = true }) {
                    Text("Лимит на ${rule.perAccusative}", style = Ui.small, color = Ui.colors.soft)
                    FitText(money(rule.amount, budget.currency), Ui.hero, color = if (rule.amount == 0L) Ui.colors.soft else Ui.colors.text)
                    Text("Нажмите, чтобы изменить", style = Ui.tiny, color = Ui.colors.soft)
                }
            }
            Panel {
                SwitchRow(
                    "Активен", rule.active && !finished,
                    { on ->
                        rule = rule.copy(active = on)
                        // Включить закончившийся бюджет можно, только сняв прошедшую дату окончания.
                        if (on && finished) budget = budget.copy(endDate = null)
                    },
                    hint = if (finished) "Закончился ${Dates.full(budget.endDate!!)}. Включение снимет дату окончания" else null,
                )
                Divider()
                InputRow("Название", budget.name, { budget = budget.copy(name = it) }, placeholder = "Например, Питание", maxLength = 40)
                if (data.currencies.size > 1 || budget.currency != data.currency) {
                    Divider()
                    FieldRow("Валюта", value = "${budget.currency} ${Currencies.symbol(budget.currency)}", hint = "Считаются траты только в ней", onClick = { pickCurrency = true })
                }
            }
            Panel {
                FieldRow("Период", icon = R.drawable.ic_repeat, value = rule.cycle.title, hint = rule.cycle.explain(data.prefs.billingDay), onClick = { pickCycle = true })
                if (rule.cycle == Cycle.CUSTOM) {
                    Divider()
                    DaysRow("Обновлять через, дней", rule.customDays) { rule = rule.copy(customDays = it) }
                }
                Divider()
                FieldRow("Дата начала", icon = R.drawable.ic_calendar, value = Dates.full(budget.startDate), hint = "Раньше этого дня бюджет ничего не считает", onClick = { pickStart = true })
                Divider()
                SwitchRow(
                    "Дата окончания", budget.endDate != null, { on -> if (on) pickEnd = true else budget = budget.copy(endDate = null) },
                    hint = "После неё бюджет перестанет считать траты и уйдёт в «Не действуют». Без даты он бессрочный",
                )
                budget.endDate?.let {
                    Divider()
                    FieldRow("Последний день", value = Dates.full(it), onClick = { pickEnd = true })
                }
            }
            SectionTitle("Категории расходов", Modifier.padding(top = 0.dp))
            Panel(padding = PaddingValues(vertical = 10.dp)) {
                LazyHorizontalGrid(
                    GridCells.Fixed(3), Modifier.fillMaxWidth().height(324.dp.withFont()), contentPadding = PaddingValues(horizontal = 8.dp),
                ) {
                    val archivedInside = data.categories.filter { it.archived && it.id in included }
                    items(data.categories(CategoryKind.EXPENSE) + archivedInside, key = { it.id }) { category ->
                        val auto = rule.allUnselected && category.id in free && category.id !in excluded && category.id !in included
                        // Сколько бюджетов следят за категорией, считая и этот, если она в нём отмечена.
                        val others = data.engine.plans.count { it.budget.id != id && it.runsAt(data.today) && category.id in it.ruleAt(data.today).included }
                        CategoryCell(category, category.id in included || auto, others + if (category.id in included) 1 else 0) { toggle(category) }
                    }
                }
            }
            Panel {
                SwitchRow(
                    "Все невыбранные категории", rule.allUnselected, { rule = rule.copy(allUnselected = it) },
                    hint = "Сами добавятся категории, которых нет ни в одном активном бюджете. Лишние снимите нажатием",
                )
            }
            SectionTitle("Остаток и перерасход", Modifier.padding(top = 0.dp))
            Panel {
                SwitchRow(
                    "Перенос остатка", rule.carryOver, { on -> rule = rule.copy(carryOver = on).sharedWith() },
                    hint = if (rule.carryOver && rule.passTo.isNotEmpty()) "Доля «Себе» прибавится ${rule.cycle.toNext}" else "Неистраченное прибавится ${rule.cycle.toNext}",
                )
                Divider()
                SwitchRow(
                    "Передавать остаток", rule.passTo.isNotEmpty(),
                    { on -> if (!on) rule = rule.copy(passTo = emptyList()) else if (receivers.isEmpty()) nobody = true else pickReceivers = true },
                    hint = "Неистраченное уйдёт одному или нескольким бюджетам, как только период закончится",
                )
                if (rule.passTo.isNotEmpty()) {
                    Divider()
                    val own = if (rule.allUnselected) included + (free - excluded) else included
                    ShareRows(budget, rule, own, { rule = rule.copy(passTo = it) }) { if (receivers.isEmpty()) nobody = true else pickReceivers = true }
                }
                Divider()
                SwitchRow(
                    "Вычитать перерасход", rule.carryDebt, { rule = rule.copy(carryDebt = it) },
                    hint = "Потраченное сверх лимита вычтется ${rule.cycle.fromNext}",
                )
            }
            Panel {
                SwitchRow(
                    "Только на остатках", rule.onlyReceived,
                    // Полученное обычно хотят копить. Не нужно: перенос можно выключить.
                    { on -> rule = rule.copy(onlyReceived = on, carryOver = rule.carryOver || on && rule.passTo.isEmpty()) },
                    hint = "Своего лимита нет: бюджет живёт на том, что передали другие",
                )
                if (giverNames.isNotEmpty() || rule.onlyReceived) {
                    Divider()
                    Text(
                        if (giverNames.isNotEmpty()) "Сюда передают остаток: $giverNames" else "Пока сюда никто не передаёт. Откройте другой бюджет, включите «Передавать остаток» и выберите этот.",
                        style = Ui.small, color = if (giverNames.isNotEmpty()) Ui.colors.soft else Ui.colors.warning, modifier = Modifier.padding(horizontal = 16.dp, vertical = 12.dp),
                    )
                }
            }
            Panel { InputRow("Примечание", budget.note, { budget = budget.copy(note = it) }, placeholder = "Необязательно", singleLine = false, maxLength = 500, style = Ui.body) }
            if (plan != null) {
                Text(
                    data.whenApplies(ruleBefore, rule, budgetBefore, budget),
                    style = Ui.small, color = Ui.colors.soft, textAlign = TextAlign.Center, modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp),
                )
                TextAction("Удалить бюджет", { deleting = true }, Modifier.fillMaxWidth(), color = Ui.colors.expense)
            }
            Spacer(Modifier.height(24.dp))
        }
    }

    if (editSum) AmountSheet("Лимит", rule.amount, budget.currency, { rule = rule.copy(amount = it) }, { editSum = false })
    if (pickCycle) ChoiceSheet("Период бюджета", Cycle.entries, rule.cycle, { it.title }, { rule = rule.copy(cycle = it) }, { pickCycle = false }, { it.explain(data.prefs.billingDay) })
    if (pickStart) DateDialog(budget.startDate, { budget = budget.copy(startDate = it, endDate = budget.endDate?.takeIf { end -> end >= it }) }, { pickStart = false })
    if (pickEnd) DateDialog(budget.endDate ?: data.period.end, { budget = budget.copy(endDate = it) }, { pickEnd = false }, min = budget.startDate)
    if (pickCurrency) {
        ChoiceSheet("Валюта бюджета", data.currencies, budget.currency, { "$it ${Currencies.symbol(it)}" }, {
            // Остатки ходят только внутри одной валюты.
            if (it != budget.currency) rule = rule.copy(passTo = emptyList())
            budget = budget.copy(currency = it)
        }, { pickCurrency = false })
    }
    if (pickReceivers) {
        ReceiversSheet(receivers, rule.passTo.map { it.budgetId }, { rule = rule.sharedWith(it) }, { pickReceivers = false })
    }
    if (nobody) {
        AskDialog(
            "Передавать пока некому", "Создайте ещё один бюджет в этой же валюте. Бюджеты, которые сами передают остаток этому, не подходят: деньги ходили бы по кругу.",
            yes = "Понятно", no = null, onYes = { nobody = false }, onNo = { nobody = false },
        )
    }
    if (deleting && plan != null) {
        AskDialog(
            "Удалить бюджет «${plan.budget.name}»?", "Он уйдёт в архив, операции не изменятся. Вернуть его можно в конце списка бюджетов." +
                if (giverNames.isEmpty()) "" else "\n\nСюда передают остаток: $giverNames. После удаления этот бюджет его не получит.",
            yes = "Удалить", danger = true, onNo = { deleting = false },
            onYes = {
                actions.act { setBudgetArchived(plan.budget, true, data.billing) }
                nav.back()
            },
        )
    }
}

@Composable
private fun CategoryCell(category: Category, on: Boolean, budgets: Int, onClick: () -> Unit) {
    Column(
        Modifier.width(88.dp.withFont()).fillMaxHeight().clip(CardShape).clickable(onClick = onClick).padding(top = 6.dp).semantics { selected = on },
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Box(Modifier.size(64.dp)) {
            Badge(category.icon, category.color, 64.dp, selected = on)
            if (budgets > 0) {
                Box(
                    Modifier.offset((-6).dp, 0.dp).size(22.dp).clip(CircleShape).background(Ui.colors.inset).semantics { contentDescription = "Бюджетов: $budgets" },
                    contentAlignment = Alignment.Center,
                ) { Text(budgets.toString(), style = Ui.tiny, color = Ui.colors.text) }
            }
        }
        Text(category.title, style = Ui.tiny, color = if (on) Ui.colors.text else Ui.colors.soft, textAlign = TextAlign.Center, maxLines = 2, overflow = TextOverflow.Ellipsis, modifier = Modifier.padding(horizontal = 2.dp, vertical = 3.dp))
    }
}

/** С какого дня подействует правка. */
private fun Ledger.whenApplies(ruleBefore: BudgetRule, rule: BudgetRule, budgetBefore: Budget, budget: Budget): String {
    if (budget.startDate != budgetBefore.startDate) return "Дата начала другая: бюджет будет посчитан заново с ${Dates.full(budget.startDate)}."
    val effect = effectOf(ruleBefore, rule, budget.startDate, today, billing)
    val terms = Dates.full(effect.terms)
    return if (effect.terms == effect.remainder) "Новые условия действуют с $terms. Всё, что было раньше, считается по старым."
    else "Новый лимит и категории действуют с $terms, остаток и перерасход считаются с ${Dates.full(effect.remainder)}. Прошлые расчётные периоды не меняются."
}

/** «Неистраченное прибавится…»: словами того периода, который выбран. */
private val Cycle.toNext: String
    get() = when (this) {
        Cycle.DAY -> "к следующему дню"
        Cycle.WEEK -> "к следующей неделе"
        Cycle.MONTH -> "к следующему месяцу"
        Cycle.YEAR -> "к следующему году"
        Cycle.CUSTOM -> "к следующему отрезку"
    }

/** «Потраченное сверх лимита вычтется…» */
private val Cycle.fromNext: String
    get() = when (this) {
        Cycle.DAY -> "из следующего дня"
        Cycle.WEEK -> "из следующей недели"
        Cycle.MONTH -> "из следующего месяца"
        Cycle.YEAR -> "из следующего года"
        Cycle.CUSTOM -> "из следующего отрезка"
    }

private val BudgetRule.perAccusative: String
    get() = when (cycle) {
        Cycle.WEEK -> "неделю"
        else -> per
    }

private fun Cycle.explain(billingDay: Int): String = when (this) {
    Cycle.DAY -> "Новый лимит каждый день"
    Cycle.WEEK -> "С понедельника по воскресенье"
    Cycle.MONTH -> "Вместе с расчётным периодом, с $billingDay-го числа"
    Cycle.YEAR -> "Двенадцать расчётных периодов подряд"
    Cycle.CUSTOM -> "Через заданное число дней от даты начала"
}
