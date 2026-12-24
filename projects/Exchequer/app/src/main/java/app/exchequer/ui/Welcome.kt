package app.exchequer.ui

import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.rememberScrollState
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
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import app.exchequer.BuildConfig
import app.exchequer.R
import app.exchequer.data.AccountType
import app.exchequer.data.Keys
import app.exchequer.ui.accounts.template
import app.exchequer.ui.parts.AmountSheet
import app.exchequer.ui.parts.AppBar
import app.exchequer.ui.parts.Badge
import app.exchequer.ui.parts.BottomArea
import app.exchequer.ui.parts.Divider
import app.exchequer.ui.parts.FieldRow
import app.exchequer.ui.parts.MainButton
import app.exchequer.ui.parts.Page
import app.exchequer.ui.parts.Panel
import app.exchequer.ui.parts.Sheet
import app.exchequer.ui.parts.SwitchRow
import app.exchequer.ui.parts.TextAction
import app.exchequer.ui.settings.rememberRestore

/** Первый запуск: без счёта нельзя записать ни одной операции, поэтому предлагаем завести их сразу. */
@Composable
fun WelcomeScreen() {
    val actions = actions
    var cashOn by rememberSaveable { mutableStateOf(true) }
    var cardOn by rememberSaveable { mutableStateOf(true) }
    var cash by rememberSaveable { mutableLongStateOf(0) }
    var card by rememberSaveable { mutableLongStateOf(0) }
    var editing by remember { mutableStateOf<AccountType?>(null) }
    val cashTemplate = AccountType.CASH.template()
    val cardTemplate = AccountType.DEBIT.template()
    Page(
        bar = {},
        bottom = {
            BottomArea {
                MainButton("Начать", {
                    actions.act {
                        if (cashOn) createAccount(cashTemplate.copy(initialBalance = cash))
                        if (cardOn) createAccount(cardTemplate.copy(initialBalance = card))
                        set(Keys.STARTED, true)
                    }
                })
            }
        },
    ) {
        Column(Modifier.verticalScroll(rememberScrollState()).statusBarsPadding().padding(horizontal = 16.dp), horizontalAlignment = Alignment.CenterHorizontally) {
            Image(painterResource(R.drawable.launcher_coin), null, Modifier.padding(top = 12.dp).size(190.dp))
            Text("Exchequer", style = Ui.hero, color = Ui.colors.text)
            Text("Учёт личных денег. Данные хранятся только на этом телефоне.", style = Ui.body, color = Ui.colors.soft, textAlign = TextAlign.Center, modifier = Modifier.padding(horizontal = 24.dp, vertical = 8.dp))
            Spacer(Modifier.height(12.dp))
            Panel {
                SwitchRow("Наличные", cashOn, { cashOn = it })
                if (cashOn) {
                    Divider()
                    FieldRow("Сколько сейчас", lead = { Badge(cashTemplate.icon, cashTemplate.color, 38.dp) }, value = money(cash, "RUB"), onClick = { editing = AccountType.CASH })
                }
            }
            Spacer(Modifier.height(12.dp))
            Panel {
                SwitchRow("Дебетовая карта", cardOn, { cardOn = it })
                if (cardOn) {
                    Divider()
                    FieldRow("Сколько сейчас", lead = { Badge(cardTemplate.icon, cardTemplate.color, 38.dp) }, value = money(card, "RUB"), onClick = { editing = AccountType.DEBIT })
                }
            }
            Text("Другие счета, кредитки и кредиты можно добавить позже на экране «Счета».", style = Ui.small, color = Ui.colors.soft, textAlign = TextAlign.Center, modifier = Modifier.padding(16.dp))
            TextAction("Восстановить из резервной копии", rememberRestore(), Modifier.padding(bottom = 16.dp))
        }
    }
    editing?.let { type ->
        AmountSheet(
            type.template().name, if (type == AccountType.CASH) cash else card, "RUB",
            { if (type == AccountType.CASH) cash = it else card = it }, { editing = null }, allowNegative = true,
        )
    }
}

/** Заглушка «Благодарность»: наполнение решит владелец позже. */
@Composable
fun ThanksScreen() {
    var licenses by remember { mutableStateOf(false) }
    Column(Modifier.fillMaxSize()) {
        AppBar("Благодарность")
        Column(Modifier.fillMaxWidth().weight(1f).padding(32.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
            Image(painterResource(R.drawable.launcher_coin), null, Modifier.size(210.dp))
            Text("Спасибо, что пользуетесь Exchequer", style = Ui.title, color = Ui.colors.text, textAlign = TextAlign.Center)
            Text("Версия ${BuildConfig.VERSION_NAME}", style = Ui.small, color = Ui.colors.soft, modifier = Modifier.padding(vertical = 8.dp))
            TextAction("Лицензии", { licenses = true }, color = Ui.colors.soft)
        }
    }
    if (licenses) {
        val context = LocalContext.current
        val text = remember { context.assets.open("licenses.txt").bufferedReader().use { it.readText() } }
        Sheet("Лицензии", { licenses = false }) {
            Text(text, style = Ui.small, color = Ui.colors.soft, modifier = Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()))
        }
    }
}
