package app.exchequer.ui.accounts

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.exchequer.R
import app.exchequer.data.Account
import app.exchequer.data.AccountType
import app.exchequer.data.ChartSpan
import app.exchequer.data.Currencies
import app.exchequer.data.Keys
import app.exchequer.domain.AccountState
import app.exchequer.domain.Totals
import app.exchequer.ui.Route
import app.exchequer.ui.Ui
import app.exchequer.ui.actions
import app.exchequer.ui.finance.Expander
import app.exchequer.ui.ledger
import app.exchequer.ui.money
import app.exchequer.ui.nav
import app.exchequer.ui.parts.AppBar
import app.exchequer.ui.parts.Badge
import app.exchequer.ui.parts.Divider
import app.exchequer.ui.parts.Empty
import app.exchequer.ui.parts.FitText
import app.exchequer.ui.parts.IconAction
import app.exchequer.ui.parts.Panel
import app.exchequer.ui.parts.SectionTitle
import app.exchequer.ui.parts.Segments
import app.exchequer.ui.parts.SoftButton
import app.exchequer.ui.parts.TextAction

/** Счета: итоги по валютам, общий график и список. */
@Composable
fun AccountsScreen() {
    val data = ledger
    val nav = nav
    val actions = actions
    var archive by rememberSaveable { mutableStateOf(false) }
    var chartSetup by remember { mutableStateOf(false) }
    val archived = data.accounts.filter { it.archived }
    Column {
        AppBar("Счета")
        LazyColumn(Modifier.weight(1f), contentPadding = PaddingValues(start = 16.dp, end = 16.dp, bottom = 24.dp)) {
            items(data.totals, key = { "total-${it.currency}" }) { TotalsPanel(it) }
            if (data.liveAccounts.isNotEmpty()) {
                item(key = "chart") {
                    Panel(Modifier.padding(top = 2.dp), PaddingValues(start = 14.dp, end = 14.dp, top = 6.dp, bottom = 14.dp)) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Segments(
                                listOf(ChartSpan.PERIOD to "Период", ChartSpan.HALF_YEAR to "Полгода", ChartSpan.YEAR to "Год"),
                                data.prefs.chartSpan, { actions.set(Keys.CHART_SPAN, it.name) }, Modifier.weight(1f),
                            )
                            IconAction(R.drawable.ic_settings, "Настройки графика счетов", { chartSetup = true }, tint = Ui.colors.accent)
                        }
                        if (data.currencies.size > 1) {
                            Segments(data.currencies.map { it to Currencies.symbol(it) }, data.currency, { actions.set(Keys.CURRENCY, it) }, Modifier.fillMaxWidth().padding(vertical = 6.dp))
                        }
                        Spacer(Modifier.height(10.dp))
                        AccountsChart()
                    }
                }
            }
            item(key = "title") { SectionTitle("Мои счета") }
            if (data.liveAccounts.isEmpty()) {
                item(key = "empty") {
                    Panel { Empty("Счетов пока нет", "Добавьте наличные, карту, кредитку, кредит или свой счёт.") }
                }
            }
            items(data.liveAccounts, key = { it.id }) { account -> AccountRow(data.states.getValue(account.id)) { nav.go(Route.AccountCard(account.id)) } }
            item(key = "add") { SoftButton("Добавить счёт", { nav.go(Route.EditAccount()) }, Modifier.fillMaxWidth().padding(top = 6.dp), R.drawable.ic_plus) }
            if (archived.isNotEmpty()) {
                item(key = "archive") {
                    Panel(Modifier.padding(top = 20.dp)) {
                        Row(Modifier.fillMaxWidth().clickable { archive = !archive }.heightIn(min = 52.dp).padding(horizontal = 16.dp), verticalAlignment = Alignment.CenterVertically) {
                            Icon(painterResource(R.drawable.ic_archive), null, Modifier.size(20.dp), tint = Ui.colors.soft)
                            Text("Архив", style = Ui.medium, color = Ui.colors.soft, modifier = Modifier.weight(1f).padding(start = 12.dp))
                            Text(archived.size.toString(), style = Ui.medium, color = Ui.colors.soft)
                            Expander(archive)
                        }
                        if (archive) {
                            for (account in archived) {
                                Divider()
                                Row(Modifier.fillMaxWidth().clickable { nav.go(Route.AccountCard(account.id)) }.padding(start = 16.dp, top = 6.dp, bottom = 6.dp, end = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                                    Badge(account.icon, account.color, 36.dp, off = true)
                                    Text(account.name, style = Ui.medium, color = Ui.colors.soft, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f).padding(start = 12.dp))
                                    TextAction("Вернуть", { actions.act { restoreAccount(account.id) } })
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    if (chartSetup) ChartSetupSheet { chartSetup = false }
}

@Composable
private fun TotalsPanel(total: Totals) {
    Panel(Modifier.padding(bottom = 10.dp), PaddingValues(16.dp)) {
        Text("Общий баланс", style = Ui.small, color = Ui.colors.soft)
        FitText(money(total.balance, total.currency), Ui.hero, color = if (total.balance < 0) Ui.colors.expense else Ui.colors.text)
        Row(Modifier.padding(top = 12.dp)) {
            Figure("Чистые активы", total.net, total.currency, Modifier.weight(1f), if (total.net < 0) Ui.colors.expense else Ui.colors.text)
            Figure("Активы", total.assets, total.currency, Modifier.weight(1f), Ui.colors.text)
            Figure("Обязательства", total.liabilities, total.currency, Modifier.weight(1f), Ui.colors.text)
        }
    }
}

@Composable
fun Figure(title: String, sum: Long, currency: String, modifier: Modifier = Modifier, color: androidx.compose.ui.graphics.Color = Ui.colors.text) {
    Column(modifier.padding(end = 8.dp)) {
        FitText(title, Ui.tiny, color = Ui.colors.soft, min = 8.sp)
        FitText(money(sum, currency), Ui.strong, color = color)
    }
}

@Composable
private fun AccountRow(state: AccountState, onClick: () -> Unit) {
    val account = state.account
    Panel(Modifier.padding(bottom = 8.dp), onClick = onClick) {
        Row(Modifier.fillMaxWidth().heightIn(min = 72.dp).padding(horizontal = 14.dp, vertical = 10.dp), verticalAlignment = Alignment.CenterVertically) {
            Badge(account.icon, account.color, 48.dp)
            Column(Modifier.weight(1f).padding(horizontal = 12.dp)) {
                Text(account.name, style = Ui.strong, color = Ui.colors.text, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(state.line(), style = Ui.body, color = if (state.shown < 0 && !account.type.isLiability) Ui.colors.expense else Ui.colors.soft)
            }
            Icon(painterResource(R.drawable.ic_right), null, Modifier.size(20.dp), tint = Ui.colors.soft)
        }
    }
}

/** Вторая строка счёта: баланс, а у долга сколько осталось заплатить. */
@Composable
private fun AccountState.line(): String = when {
    !account.type.isLiability -> money(balance, account.currency)
    overpaid > 0 -> "Переплата ${money(overpaid, account.currency)}"
    owed == 0L -> "Долга нет"
    else -> "Долг ${money(owed, account.currency)}"
}

val AccountType.title: String
    get() = when (this) {
        AccountType.CASH -> "Наличные"
        AccountType.DEBIT -> "Дебетовая карта"
        AccountType.CREDIT_CARD -> "Кредитная карта"
        AccountType.LOAN -> "Кредит"
        AccountType.CUSTOM -> "Свой счёт"
    }

/** С чего начинается новый счёт этого типа. */
fun AccountType.template(): Account = when (this) {
    AccountType.CASH -> Account(type = this, name = title, icon = "wallet", color = 0xFF7FA35B.toInt())
    AccountType.DEBIT -> Account(type = this, name = title, icon = "cards", color = 0xFF5B8DB8.toInt())
    AccountType.CREDIT_CARD -> Account(type = this, name = title, icon = "cards", color = 0xFFC75B4E.toInt(), inTotalBalance = false, inAssets = false)
    AccountType.LOAN -> Account(type = this, name = title, icon = "bank", color = 0xFF8E74B8.toInt(), inTotalBalance = false, inAssets = false, inExpenses = false)
    AccountType.CUSTOM -> Account(type = this, name = "", icon = "piggy", color = 0xFFD1A93A.toInt())
}
