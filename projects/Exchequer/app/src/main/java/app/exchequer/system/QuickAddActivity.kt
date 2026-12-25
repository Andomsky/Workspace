package app.exchequer.system

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.exchequer.HomeActivity
import app.exchequer.R
import app.exchequer.app
import app.exchequer.data.CategoryKind
import app.exchequer.data.Keys
import app.exchequer.data.Ledger
import app.exchequer.data.OpType
import app.exchequer.data.OperationDraft
import app.exchequer.domain.Calculator
import app.exchequer.ui.AppFrame
import app.exchequer.ui.Ui
import app.exchequer.ui.actions
import app.exchequer.ui.inRussian
import app.exchequer.ui.ledger
import app.exchequer.ui.money
import app.exchequer.ui.parts.AccountSheet
import app.exchequer.ui.parts.Badge
import app.exchequer.ui.parts.CalculatorPad
import app.exchequer.ui.parts.CalculatorSaver
import app.exchequer.ui.parts.CalculatorValue
import app.exchequer.ui.parts.CardShape
import app.exchequer.ui.parts.Empty
import app.exchequer.ui.parts.IconAction
import app.exchequer.ui.parts.MainButton
import app.exchequer.ui.parts.Segments
import app.exchequer.ui.parts.StepButton
import app.exchequer.ui.parts.TextAction
import app.exchequer.ui.parts.withFont

/** Небольшое окно поверх рабочего стола: сумма, категория, готово. Само приложение не открывается. */
class QuickAddActivity : ComponentActivity() {
    override fun attachBaseContext(base: Context) = super.attachBaseContext(base.inRussian())

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        val income = intent.getBooleanExtra(INCOME, false)
        setContent {
            val data by app.repository.ledger.collectAsStateWithLifecycle()
            data?.let {
                AppFrame(it, app.actions) {
                    QuickAdd(
                        income, onClose = ::finish,
                        onOpenApp = {
                            startActivity(Intent(this, HomeActivity::class.java))
                            finish()
                        },
                        onSaved = { text ->
                            Toast.makeText(this, text, Toast.LENGTH_SHORT).show()
                            finish()
                        },
                    )
                }
            }
        }
    }

    companion object {
        private const val INCOME = "income"

        fun plainIntent(context: Context, income: Boolean): Intent = Intent(context, QuickAddActivity::class.java)
            .putExtra(INCOME, income).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TASK)

        fun intent(context: Context, income: Boolean): PendingIntent = PendingIntent.getActivity(
            context, if (income) 11 else 10, plainIntent(context, income), PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
    }
}

private const val RECENT_DAYS = 90L

/** Сначала категории, которыми пользовались чаще всего за последние три месяца. */
private fun Ledger.frequentFirst(kind: CategoryKind) = operations.asReversed().takeWhile { it.date >= today.minusDays(RECENT_DAYS) }
    .groupingBy { it.categoryId }.eachCount().let { used -> categories(kind).sortedByDescending { used[it.id] ?: 0 } }

@Composable
fun QuickAdd(startIncome: Boolean, onClose: () -> Unit, onOpenApp: () -> Unit, onSaved: (String) -> Unit) {
    val data = ledger
    val actions = actions
    var income by rememberSaveable { mutableStateOf(startIncome) }
    var sum by rememberSaveable(stateSaver = CalculatorSaver) { mutableStateOf(Calculator()) }
    var categoryId by rememberSaveable { mutableStateOf<Long?>(null) }
    // По умолчанию последний счёт, которым пользовался сам виджет. В приложении счёт по-прежнему не выбран.
    var accountId by rememberSaveable { mutableStateOf(data.prefs.widgetAccount?.takeIf { id -> data.spendingAccounts.any { it.id == id } }) }
    var pickAccount by remember { mutableStateOf(false) }

    val kind = if (income) CategoryKind.INCOME else CategoryKind.EXPENSE
    val categories = remember(data, kind) { data.frequentFirst(kind) }
    val account = data.account(accountId)
    val category = data.category(categoryId)?.takeIf { it.kind == kind }

    fun save() {
        val amount = sum.value ?: return
        val from = account ?: return
        val what = category ?: return
        val draft = OperationDraft(type = if (income) OpType.INCOME else OpType.EXPENSE, date = data.today, amount = amount, accountId = from.id, categoryId = what.id)
        actions.act {
            save(draft)
            set(Keys.WIDGET_ACCOUNT, from.id)
        }
        onSaved("${what.name}: ${data.money(amount, from.currency)}")
    }

    Box(
        Modifier.fillMaxSize().background(Color.Black.copy(alpha = 0.45f)).clickable(remember { MutableInteractionSource() }, null, onClickLabel = "Закрыть", onClick = onClose),
        contentAlignment = Alignment.BottomCenter,
    ) {
        Column(
            Modifier.fillMaxWidth().clip(RoundedCornerShape(topStart = 28.dp, topEnd = 28.dp)).background(Ui.colors.background)
                // Нажатия по самому окну не должны его закрывать.
                .clickable(remember { MutableInteractionSource() }, null) {}
                .navigationBarsPadding().padding(top = 12.dp, bottom = 14.dp),
        ) {
            // Лента категорий идёт от края до края, у остального поля по бокам.
            val sides = Modifier.padding(horizontal = 16.dp)
            Row(sides, verticalAlignment = Alignment.CenterVertically) {
                Segments(listOf(false to "Расход", true to "Доход"), income, { income = it }, Modifier.weight(1f))
                IconAction(R.drawable.ic_close, "Закрыть", onClose, tint = Ui.colors.soft)
            }
            if (data.spendingAccounts.isEmpty()) {
                Empty("Сначала нужен счёт", "Откройте Exchequer и добавьте наличные или карту.")
                MainButton("Открыть приложение", onOpenApp, sides)
                return@Column
            }
            CalculatorValue(sum, account?.currency ?: data.currency, { sum = it }, Modifier.fillMaxWidth().padding(horizontal = 24.dp, vertical = 10.dp))
            LazyRow(contentPadding = PaddingValues(start = 12.dp, end = 12.dp, bottom = 10.dp), horizontalArrangement = Arrangement.spacedBy(2.dp)) {
                items(categories, key = { it.id }) { item ->
                    Column(
                        Modifier.width(76.dp.withFont()).clip(CardShape).clickable { categoryId = item.id }.padding(vertical = 6.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                    ) {
                        Badge(item.icon, item.color, 52.dp, selected = item.id == category?.id)
                        Text(item.name, style = Ui.tiny, color = Ui.colors.text, textAlign = TextAlign.Center, maxLines = 2, minLines = 2, overflow = TextOverflow.Ellipsis, modifier = Modifier.padding(start = 2.dp, end = 2.dp, top = 4.dp))
                    }
                }
            }
            CalculatorPad(sum, { sum = it }, sides, keyHeight = 48.dp)
            Column(sides.padding(top = 10.dp)) {
                StepButton(
                    if (income) "Записать доход" else "Записать расход", ::save,
                    when {
                        (sum.value ?: 0) <= 0 -> "Укажите сумму" to {}
                        category == null -> "Выберите категорию" to {}
                        account == null -> "Выберите счёт" to { pickAccount = true }
                        else -> null
                    },
                )
            }
            // Маленькая кнопка смены счёта появляется, когда начали вводить сумму.
            if (sum.text.isNotEmpty()) {
                Row(sides.fillMaxWidth(), horizontalArrangement = Arrangement.Center, verticalAlignment = Alignment.CenterVertically) {
                    Text(if (account == null) "Счёт не выбран" else "${if (income) "На счёт" else "Со счёта"}: ${account.name}", style = Ui.small, color = Ui.colors.soft, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f, fill = false))
                    TextAction(if (account == null) "Выбрать" else "Сменить счёт", { pickAccount = true })
                }
            }
        }
    }
    if (pickAccount) AccountSheet(if (income) "Счёт зачисления" else "Счёт списания", data.spendingAccounts, accountId, { accountId = it.id }, { pickAccount = false })
}
