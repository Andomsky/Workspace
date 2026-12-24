package app.exchequer.ui.accounts

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.dp
import app.exchequer.R
import app.exchequer.data.Account
import app.exchequer.data.AccountType
import app.exchequer.data.CategoryKind
import app.exchequer.data.Currencies
import app.exchequer.data.Keys
import app.exchequer.data.LoanOrigin
import app.exchequer.domain.AccountState
import app.exchequer.ui.Ui
import app.exchequer.ui.actions
import app.exchequer.ui.ledger
import app.exchequer.ui.money
import app.exchequer.ui.nav
import app.exchequer.ui.operation.CategorySheet
import app.exchequer.ui.parts.AccountSheet
import app.exchequer.ui.parts.AmountSheet
import app.exchequer.ui.parts.AppBar
import app.exchequer.ui.parts.AskDialog
import app.exchequer.ui.parts.Badge
import app.exchequer.ui.parts.BottomArea
import app.exchequer.ui.parts.ChoiceRow
import app.exchequer.ui.parts.ChoiceSheet
import app.exchequer.ui.parts.ColorRows
import app.exchequer.ui.parts.Divider
import app.exchequer.ui.parts.FieldRow
import app.exchequer.ui.parts.IconAction
import app.exchequer.ui.parts.IconGroups
import app.exchequer.ui.parts.InputRow
import app.exchequer.ui.parts.MainButton
import app.exchequer.ui.parts.Page
import app.exchequer.ui.parts.Panel
import app.exchequer.ui.parts.SectionTitle
import app.exchequer.ui.parts.Sheet
import app.exchequer.ui.parts.StepButton
import app.exchequer.ui.parts.SwitchRow
import app.exchequer.ui.parts.recordSaver
import app.exchequer.ui.parts.rememberCloseGuard

private enum class Origin(val title: String, val hint: String) {
    ACCOUNT("Зачислены на счёт", "Баланс счёта вырастет, доходом это не считается"),
    SPENT("Сразу потрачены на покупку", "Запишется расход с категорией"),
    EARLIER("Кредит взят раньше", "Запишется только остаток долга"),
}

private enum class Amount { INITIAL, LIMIT, DEBT, INTEREST, LOAN }

/** Создание и правка счёта. [id] = 0: новый. */
@Composable
fun AccountEditor(id: Long) {
    val data = ledger
    val nav = nav
    val actions = actions
    val existing = data.account(id)
    val state = data.states[id]
    val before = remember { existing ?: AccountType.DEBIT.template().copy(currency = data.currency) }
    var draft by rememberSaveable(stateSaver = recordSaver<Account>()) { mutableStateOf(before) }
    var debt by rememberSaveable { mutableLongStateOf(state?.debt ?: 0) }
    var interest by rememberSaveable { mutableLongStateOf(state?.interest ?: 0) }
    var origin by rememberSaveable { mutableStateOf(Origin.ACCOUNT) }
    var originAccount by rememberSaveable { mutableStateOf<Long?>(null) }
    var originCategory by rememberSaveable { mutableStateOf<Long?>(null) }

    var amount by remember { mutableStateOf<Amount?>(null) }
    var pickType by remember { mutableStateOf(false) }
    var pickCurrency by remember { mutableStateOf(false) }
    var pickStyle by remember { mutableStateOf(false) }
    var pickAccount by remember { mutableStateOf(false) }
    var pickCategory by remember { mutableStateOf(false) }
    var deleting by remember { mutableStateOf(false) }

    val type = draft.type
    val isDebt = type.isLiability
    val newLoan = existing == null && type == AccountType.LOAN
    val hasHistory = remember(data, id) { data.operations.any { it.accountId == id || it.toAccountId == id } }

    fun save() {
        val clean = draft.copy(name = draft.name.trim(), note = draft.note.trim())
        actions.act {
            if (existing == null) {
                val start = when {
                    newLoan && origin != Origin.EARLIER -> clean.loanAmount
                    isDebt -> debt
                    else -> clean.initialBalance
                }
                val loanOrigin = when {
                    !newLoan || origin == Origin.EARLIER -> LoanOrigin.Earlier
                    origin == Origin.ACCOUNT -> LoanOrigin.ToAccount(originAccount!!)
                    else -> LoanOrigin.Spent(originCategory!!)
                }
                createAccount(clean.copy(initialBalance = start, initialInterest = if (isDebt) interest else 0), loanOrigin)
                if (data.liveAccounts.isEmpty()) set(Keys.CURRENCY, clean.currency)
            } else {
                updateAccount(clean)
                if (isDebt && state != null) {
                    // Рост процентов: это начисление, то есть расход. Уменьшение: просто исправление.
                    adjust(id, principal = debt - state.debt, interest = minOf(interest - state.interest, 0))
                    if (interest > state.interest) accrueInterest(id, interest - state.interest, today)
                }
            }
        }
        nav.back()
    }

    val missing: Pair<String, () -> Unit>? = when {
        draft.name.isBlank() -> "Укажите название" to {}
        type == AccountType.CREDIT_CARD && draft.creditLimit <= 0 -> "Укажите кредитный лимит" to { amount = Amount.LIMIT }
        newLoan && draft.loanAmount <= 0 -> "Укажите сумму займа" to { amount = Amount.LOAN }
        newLoan && origin == Origin.ACCOUNT && originAccount == null -> "Выберите счёт зачисления" to { pickAccount = true }
        newLoan && origin == Origin.SPENT && originCategory == null -> "Выберите категорию покупки" to { pickCategory = true }
        newLoan && origin == Origin.EARLIER && debt <= 0 -> "Укажите остаток долга" to { amount = Amount.DEBT }
        else -> null
    }
    val changed = draft != before || (state != null && isDebt && (debt != state.debt || interest != state.interest)) || (existing == null && (debt != 0L || interest != 0L))
    val close = rememberCloseGuard(changed, missing == null, ::save, nav::back)

    Page(
        bar = {
            AppBar(
                if (existing == null) "Добавить счёт" else existing.name,
                left = { IconAction(R.drawable.ic_close, "Закрыть", close) },
                right = { if (existing != null && !existing.archived) IconAction(R.drawable.ic_trash, "Удалить счёт", { deleting = true }, tint = Ui.colors.expense) },
            )
        },
        bottom = { BottomArea { StepButton("Сохранить счёт", ::save, missing) } },
    ) {
        Column(Modifier.verticalScroll(rememberScrollState()).padding(horizontal = 16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Panel {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.padding(start = 14.dp, top = 12.dp, bottom = 12.dp).clip(CircleShape).clickable(onClickLabel = "Изменить иконку и цвет") { pickStyle = true }) {
                        Badge(draft.icon, draft.color, 64.dp)
                    }
                    InputRow("Название", draft.name, { draft = draft.copy(name = it) }, Modifier.weight(1f), "Например, Копилка на отпуск", maxLength = 40, style = Ui.title)
                }
                Divider()
                FieldRow("Иконка и цвет", icon = R.drawable.ic_palette, value = "Изменить", onClick = { pickStyle = true })
            }
            Panel {
                FieldRow("Тип счёта", value = type.title, onClick = if (existing != null && isDebt) null else ({ pickType = true }))
                Divider()
                FieldRow(
                    "Валюта", value = "${draft.currency} ${Currencies.symbol(draft.currency)}",
                    hint = "Её не изменить: по счёту уже есть операции".takeIf { hasHistory }, onClick = if (hasHistory) null else ({ pickCurrency = true }),
                )
            }
            when (type) {
                AccountType.CREDIT_CARD -> Panel {
                    FieldRow("Кредитный лимит", value = money(draft.creditLimit, draft.currency), onClick = { amount = Amount.LIMIT })
                    Divider()
                    FieldRow("Текущий долг", value = money(debt, draft.currency), hint = "Доступно: ${money(draft.creditLimit - debt, draft.currency)}", onClick = { amount = Amount.DEBT })
                    Divider()
                    InterestRow(interest, draft.currency, existing != null) { amount = Amount.INTEREST }
                }
                AccountType.LOAN -> {
                    Panel {
                        FieldRow("Сумма займа", value = money(draft.loanAmount, draft.currency), onClick = { amount = Amount.LOAN })
                        Divider()
                        InputRow("Ставка, если хотите запомнить", draft.loanRate, { draft = draft.copy(loanRate = it) }, placeholder = "Например, 14,9 % годовых", maxLength = 40)
                        if (!newLoan) {
                            Divider()
                            FieldRow("Остаток долга", value = money(debt, draft.currency), onClick = { amount = Amount.DEBT })
                            Divider()
                            InterestRow(interest, draft.currency, true) { amount = Amount.INTEREST }
                        }
                    }
                    if (newLoan) {
                        SectionTitle("Деньги кредита")
                        Panel {
                            Origin.entries.forEachIndexed { i, option ->
                                if (i > 0) Divider()
                                ChoiceRow(option.title, option.hint, option == origin) { origin = option }
                            }
                        }
                        Panel {
                            when (origin) {
                                Origin.ACCOUNT -> FieldRow("Счёт зачисления", value = data.account(originAccount)?.name ?: "Выбрать", onClick = { pickAccount = true })
                                Origin.SPENT -> FieldRow("Категория покупки", value = data.category(originCategory)?.name ?: "Выбрать", onClick = { pickCategory = true })
                                Origin.EARLIER -> {
                                    FieldRow("Остаток долга сейчас", value = money(debt, draft.currency), onClick = { amount = Amount.DEBT })
                                    Divider()
                                    InterestRow(interest, draft.currency, false) { amount = Amount.INTEREST }
                                }
                            }
                        }
                    }
                }
                else -> Panel {
                    FieldRow(
                        "Начальный баланс", value = money(draft.initialBalance, draft.currency), onClick = { amount = Amount.INITIAL },
                        hint = if (existing == null) "Сколько денег на счёте сейчас" else "Сдвинет остатки за все периоды. Чтобы поправить текущий остаток, нажмите «Сверить» в карточке счёта",
                    )
                }
            }
            if (type == AccountType.CUSTOM) {
                Panel {
                    SwitchRow("Участвует в общем балансе", draft.inTotalBalance, { draft = draft.copy(inTotalBalance = it) })
                    Divider()
                    SwitchRow("Участвует в активах", draft.inAssets, { draft = draft.copy(inAssets = it) }, hint = "Активы и чистые активы на экране счетов")
                    Divider()
                    SwitchRow("Участвует в расходах", draft.inExpenses, { draft = draft.copy(inExpenses = it) }, hint = "Если выключить, счёт доступен только для переводов")
                }
            }
            if (isDebt) {
                Panel {
                    SwitchRow(
                        "Платёж сначала гасит проценты", draft.interestFirst ?: true, { draft = draft.copy(interestFirst = it) },
                        hint = if (draft.interestFirst == null) "Пока не выбрано: спросим при первом погашении" else if (draft.interestFirst == false) "Сейчас платёж уменьшает только долг" else null,
                    )
                }
            }
            Panel { InputRow("Примечание", draft.note, { draft = draft.copy(note = it) }, placeholder = "Необязательно", singleLine = false, maxLength = 500, style = Ui.body) }
            Spacer(Modifier.height(8.dp))
        }
    }

    amount?.let { field ->
        val (title, value) = when (field) {
            Amount.INITIAL -> "Начальный баланс" to draft.initialBalance
            Amount.LIMIT -> "Кредитный лимит" to draft.creditLimit
            Amount.DEBT -> (if (type == AccountType.LOAN) "Остаток долга" else "Текущий долг") to debt
            Amount.INTEREST -> "Накопленные проценты" to interest
            Amount.LOAN -> "Сумма займа" to draft.loanAmount
        }
        AmountSheet(title, value, draft.currency, {
            when (field) {
                Amount.INITIAL -> draft = draft.copy(initialBalance = it)
                Amount.LIMIT -> draft = draft.copy(creditLimit = it)
                Amount.DEBT -> debt = it
                Amount.INTEREST -> interest = it
                Amount.LOAN -> draft = draft.copy(loanAmount = it)
            }
        }, { amount = null }, allowNegative = field == Amount.INITIAL)
    }
    if (pickType) {
        val options = if (existing == null) AccountType.entries else AccountType.entries.filter { !it.isLiability }
        ChoiceSheet("Тип счёта", options, type, { it.title }, { draft = draft.changeType(it) }, { pickType = false }, hint = { it.about })
    }
    if (pickCurrency) {
        ChoiceSheet("Валюта", Currencies.all, Currencies.all.firstOrNull { it.code == draft.currency }, { "${it.code} ${it.symbol}" }, {
            draft = draft.copy(currency = it.code)
            originAccount = null
        }, { pickCurrency = false }, hint = { it.title })
    }
    if (pickStyle) {
        Sheet("Иконка и цвет", { pickStyle = false }) {
            Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()), horizontalAlignment = Alignment.CenterHorizontally) {
                Badge(draft.icon, draft.color, 84.dp, Modifier.padding(bottom = 12.dp))
                ColorRows(draft.color, { draft = draft.copy(color = it) })
                IconGroups(draft.icon, draft.color, { draft = draft.copy(icon = it) })
            }
            MainButton("Готово", { pickStyle = false }, Modifier.padding(top = 12.dp))
        }
    }
    if (pickAccount) AccountSheet("Счёт зачисления", data.liveAccounts.filter { !it.type.isLiability && it.currency == draft.currency }, originAccount, { originAccount = it.id }, { pickAccount = false })
    if (pickCategory) CategorySheet(data.categories(CategoryKind.EXPENSE), originCategory, { originCategory = it.id }, { pickCategory = false })
    if (deleting && state != null) {
        DeleteDialog(state, { moveTo ->
            deleting = false
            actions.act { archiveAccount(id, moveTo) }
            nav.back()
        }, { deleting = false })
    }
}

@Composable
private fun InterestRow(interest: Long, currency: String, existing: Boolean, onClick: () -> Unit) =
    FieldRow("Накопленные проценты", value = money(interest, currency), hint = if (existing) "Если увеличить, разница запишется расходом" else "Необязательно", onClick = onClick)

/** Удаление переносит счёт в архив. Если на нём остались деньги, предлагает перевести их. */
@Composable
private fun DeleteDialog(state: AccountState, onDelete: (Long?) -> Unit, onClose: () -> Unit) {
    val data = ledger
    val account = state.account
    val targets = data.liveAccounts.filter { it.id != account.id && !it.type.isLiability && it.currency == account.currency }
    val hasMoney = !account.type.isLiability && state.balance > 0
    var moveTo by remember { mutableStateOf(targets.firstOrNull()?.id.takeIf { hasMoney }) }
    val plans = data.scheduled.count { it.active && (it.accountId == account.id || it.toAccountId == account.id) }
    val text = buildString {
        append("Счёт уйдёт в архив, история операций сохранится.")
        if (account.type.isLiability && state.owed > 0) append(" На нём остался долг ${data.money(state.owed, account.currency)}: он перестанет входить в обязательства.")
        if (hasMoney) append(" На счёте осталось ${data.money(state.balance, account.currency)}.")
        if (plans > 0) append(" Запланированные операции по этому счёту ($plans) отключатся.")
    }
    AskDialog("Удалить счёт «${account.name}»?", text, yes = "Удалить", danger = true, onYes = { onDelete(moveTo) }, onNo = onClose) {
        if (hasMoney && targets.isNotEmpty()) {
            Text("Куда перевести остаток?", style = Ui.strong, color = Ui.colors.text)
            Panel {
                for (target in targets) {
                    ChoiceRow(target.name, null, moveTo == target.id, { Badge(target.icon, target.color, 34.dp) }) { moveTo = target.id }
                    Divider()
                }
                ChoiceRow("Не переводить", "Деньги перестанут входить в баланс", moveTo == null) { moveTo = null }
            }
        }
    }
}

private val AccountType.about: String
    get() = when (this) {
        AccountType.CASH -> "Деньги в кошельке или дома"
        AccountType.DEBIT -> "Свои деньги на карте или в банке"
        AccountType.CREDIT_CARD -> "Лимит, долг и проценты. В общий баланс не входит"
        AccountType.LOAN -> "Заём в банке или долг человеку"
        AccountType.CUSTOM -> "Вклад, копилка, инвестиции: сами решаете, где он учитывается"
    }

/** Меняет тип, но не трогает то, что пользователь уже настроил сам. */
private fun Account.changeType(next: AccountType): Account {
    val old = type.template()
    val new = next.template()
    return copy(
        type = next,
        name = if (name.isBlank() || name == old.name) new.name else name,
        icon = if (icon == old.icon) new.icon else icon,
        color = if (color == old.color) new.color else color,
        inTotalBalance = new.inTotalBalance, inAssets = new.inAssets, inExpenses = new.inExpenses,
    )
}
