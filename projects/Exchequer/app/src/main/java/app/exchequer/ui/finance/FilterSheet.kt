package app.exchequer.ui.finance

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import app.exchequer.data.CategoryKind
import app.exchequer.data.title
import app.exchequer.domain.REPAID_GROUP
import app.exchequer.ui.accounts.AccountLine
import app.exchequer.ui.ledger
import app.exchequer.ui.parts.Badge
import app.exchequer.ui.parts.ChoiceRow
import app.exchequer.ui.parts.Divider
import app.exchequer.ui.parts.MainButton
import app.exchequer.ui.parts.Panel
import app.exchequer.ui.parts.RepaidBadge
import app.exchequer.ui.parts.SectionTitle
import app.exchequer.ui.parts.Sheet

/** Какие счета и категории показывать на главном экране. Хранится список скрытых. */
@Composable
fun FilterSheet(
    kind: CategoryKind,
    hiddenAccounts: Set<Long>,
    hiddenCategories: Set<Long>,
    onAccounts: (Set<Long>) -> Unit,
    onCategories: (Set<Long>) -> Unit,
    onClose: () -> Unit,
) {
    val data = ledger
    val accounts = data.accounts.filter { it.currency == data.currency }
    val used = data.operations.mapNotNull { it.categoryId }.toSet()
    val categories = data.categories.filter { it.kind == kind && (!it.archived || it.id in used) }
    fun Set<Long>.flip(id: Long) = if (id in this) this - id else this + id
    Sheet("Фильтры", onClose) {
        Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState())) {
            SectionTitle("Счета")
            Panel {
                accounts.forEachIndexed { i, account ->
                    if (i > 0) Divider()
                    ChoiceRow(account.name, null, account.id !in hiddenAccounts, { Badge(account.icon, account.color, 34.dp) }) { onAccounts(hiddenAccounts.flip(account.id)) }
                }
            }
            SectionTitle("Категории")
            Panel {
                categories.forEachIndexed { i, category ->
                    if (i > 0) Divider()
                    ChoiceRow(category.title, null, category.id !in hiddenCategories, { Badge(category.icon, category.color, 34.dp) }) { onCategories(hiddenCategories.flip(category.id)) }
                }
                if (kind == CategoryKind.EXPENSE && data.operations.any(data::isOwnRepayment)) {
                    Divider()
                    ChoiceRow(AccountLine.REPAID.title, null, REPAID_GROUP !in hiddenCategories, { RepaidBadge(34.dp) }) { onCategories(hiddenCategories.flip(REPAID_GROUP)) }
                }
            }
        }
        val filtered = hiddenAccounts.isNotEmpty() || hiddenCategories.isNotEmpty()
        MainButton(if (filtered) "Сбросить фильтры" else "Готово", {
            if (filtered) {
                onAccounts(emptySet())
                onCategories(emptySet())
            } else {
                onClose()
            }
        }, Modifier.padding(top = 12.dp))
    }
}
