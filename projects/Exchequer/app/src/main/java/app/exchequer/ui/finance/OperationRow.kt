package app.exchequer.ui.finance

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import app.exchequer.R
import app.exchequer.data.OpType
import app.exchequer.data.Operation
import app.exchequer.data.title
import app.exchequer.ui.Dates
import app.exchequer.ui.Route
import app.exchequer.ui.Ui
import app.exchequer.ui.ledger
import app.exchequer.ui.money
import app.exchequer.ui.nav
import app.exchequer.ui.parts.Badge
import app.exchequer.ui.parts.IconDisc
import app.exchequer.ui.parts.MovedBadge
import app.exchequer.ui.parts.RepaidBadge

/**
 * Операция в списках. Серые в сумму дня не входят: это переводы и корректировки.
 * [seenFrom]: счёт, глазами которого смотрим (в его карточке). Для него полученный перевод это приход,
 * отправленный расход, и в сумму входят оба. [mixed]: в списке вперемешку и доходы, и расходы, тогда расходы красные.
 */
@Composable
fun OperationRow(operation: Operation, modifier: Modifier = Modifier, showDate: Boolean = false, showIcon: Boolean = true, seenFrom: Long? = null, mixed: Boolean = false, indent: Dp = 16.dp) {
    val data = ledger
    val nav = nav
    val spent = operation.isSpending || (seenFrom == null && data.isOwnRepayment(operation))
    val counted = spent || operation.type == OpType.INCOME || (seenFrom != null && operation.isTransferLike)
    val category = data.category(operation.categoryId)
    val account = data.account(operation.accountId)
    val incoming = seenFrom != null && operation.toAccountId == seenFrom
    Row(
        modifier.fillMaxWidth().clickable { nav.go(Route.EditOperation(operation.id)) }
            .heightIn(min = 56.dp).padding(start = indent, end = 16.dp, top = 8.dp, bottom = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (showIcon) {
            Box(Modifier.size(38.dp), contentAlignment = Alignment.Center) {
                when {
                    category != null -> Badge(category.icon, category.color, 38.dp)
                    operation.type == OpType.ADJUSTMENT -> IconDisc(R.drawable.ic_balance)
                    operation.type == OpType.REPAYMENT -> RepaidBadge(38.dp)
                    else -> MovedBadge(38.dp)
                }
            }
            Spacer(Modifier.width(12.dp))
        }
        Column(Modifier.weight(1f)) {
            val details = buildList {
                if (showDate) add(Dates.day(operation.date, data.today))
                if (counted && !operation.isTransferLike) account?.let { add(it.name) } else if (operation.type != OpType.ADJUSTMENT) add(operation.type.title) else account?.let { add(it.name) }
            }.joinToString(" · ")
            Text(
                if (!showIcon && operation.note.isNotBlank()) operation.note else data.titleOf(operation),
                style = Ui.medium, color = if (counted) Ui.colors.text else Ui.colors.soft, maxLines = 1, overflow = TextOverflow.Ellipsis,
            )
            Text(details, style = Ui.small, color = Ui.colors.soft, maxLines = 1, overflow = TextOverflow.Ellipsis)
            if (showIcon && operation.note.isNotBlank()) {
                Text(operation.note, style = Ui.small, color = Ui.colors.soft, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
        }
        Spacer(Modifier.width(10.dp))
        val (sum, currency) = when {
            spent -> -operation.amount to data.currencyOf(operation)
            operation.type == OpType.ADJUSTMENT -> {
                // У долга рост суммы означает, что денег стало меньше.
                val change = operation.amount + operation.interestPart
                (if (account?.type?.isLiability == true) -change else change) to data.currencyOf(operation)
            }
            incoming -> operation.credited to (data.account(seenFrom)?.currency ?: "RUB")
            seenFrom != null && operation.type != OpType.INCOME -> -operation.amount to data.currencyOf(operation)
            else -> operation.amount to data.currencyOf(operation)
        }
        Text(
            money(sum, currency, plus = operation.type == OpType.INCOME || operation.type == OpType.ADJUSTMENT || incoming),
            style = Ui.tabular(Ui.medium), maxLines = 1,
            color = when {
                !counted -> Ui.colors.soft
                operation.type == OpType.INCOME || incoming -> Ui.colors.income
                mixed -> Ui.colors.expense
                else -> Ui.colors.text
            },
        )
    }
}
