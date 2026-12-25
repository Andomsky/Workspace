package app.exchequer.ui.finance

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.BasicTextField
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
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import app.exchequer.R
import app.exchequer.data.Ledger
import app.exchequer.data.Operation
import app.exchequer.domain.NEWEST_FIRST
import app.exchequer.domain.NumberStyle
import app.exchequer.ui.Dates
import app.exchequer.ui.Ui
import app.exchequer.ui.ledger
import app.exchequer.ui.parts.AppBar
import app.exchequer.ui.parts.Empty
import app.exchequer.ui.parts.FieldShape
import app.exchequer.ui.parts.IconAction
import app.exchequer.ui.parts.Panel

private const val MAX_FOUND = 300

/** Поиск по примечанию, категории, счёту, сумме и дате. */
@Composable
fun SearchScreen() {
    val data = ledger
    var query by rememberSaveable { mutableStateOf("") }
    val found = remember(data, query) { data.search(query) }
    Column {
        AppBar("Поиск")
        Row(
            Modifier.padding(horizontal = 16.dp).fillMaxWidth().height(52.dp).clip(FieldShape).background(Ui.colors.inset).padding(start = 14.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(painterResource(R.drawable.ic_search), null, Modifier.size(20.dp), tint = Ui.colors.soft)
            Spacer(Modifier.width(10.dp))
            Box(Modifier.weight(1f), contentAlignment = Alignment.CenterStart) {
                if (query.isEmpty()) Text("Примечание, категория, счёт или сумма", style = Ui.body, color = Ui.colors.soft)
                BasicTextField(
                    query, { query = it }, Modifier.fillMaxWidth().semantics { contentDescription = "Что искать" }, singleLine = true,
                    textStyle = Ui.body.copy(color = Ui.colors.text), cursorBrush = SolidColor(Ui.colors.accent),
                )
            }
            if (query.isNotEmpty()) IconAction(R.drawable.ic_close, "Очистить", { query = "" }, tint = Ui.colors.soft)
        }
        when {
            query.isBlank() -> Empty("Найдите любую операцию", "Например: «хлеб», «Кафе», «1500» или «24.12».", Modifier.padding(top = 24.dp))
            found.isEmpty() -> Empty("Ничего не нашлось", "Попробуйте короче: ищем по части слова и по точной сумме.", Modifier.padding(top = 24.dp))
            else -> LazyColumn(contentPadding = PaddingValues(16.dp)) {
                items(found, key = { it.id }) { operation -> Panel(Modifier.padding(bottom = 8.dp)) { OperationRow(operation, showDate = true, mixed = true) } }
            }
        }
    }
}

fun Ledger.search(query: String): List<Operation> {
    val words = query.trim().lowercase(Dates.ru).split(Regex("\\s+")).filter { it.isNotEmpty() }
    if (words.isEmpty()) return emptyList()
    return operations.asSequence().filter { op ->
        val text = listOf(op.note, titleOf(op), account(op.accountId)?.name.orEmpty(), Dates.full(op.date)).joinToString(" ").lowercase(Dates.ru)
        val sum = NumberStyle.PLAIN_COMMA.format(op.amount)
        words.all { word -> word in text || word.replace('.', ',') == sum }
    }.sortedWith(NEWEST_FIRST).take(MAX_FOUND).toList()
}
