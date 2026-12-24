package app.exchequer.ui.finance

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.dp
import app.exchequer.R
import app.exchequer.ui.Dates
import app.exchequer.ui.Ui
import app.exchequer.ui.ledger
import app.exchequer.ui.parts.ChoiceSheet
import app.exchequer.ui.parts.FieldShape
import app.exchequer.ui.parts.IconAction

/** Выбор расчётного периода: стрелки по соседним, нажатие открывает список. [shift]: 0 текущий, −1 прошлый. */
@Composable
fun PeriodBar(shift: Int, onShift: (Int) -> Unit, modifier: Modifier = Modifier) {
    val data = ledger
    var open by remember { mutableStateOf(false) }
    val oldest = remember(data) {
        data.operations.firstOrNull()?.let { data.billing.between(data.today, it.date) }?.coerceIn(-240, 0) ?: 0
    }
    val first = minOf(oldest, shift)
    Row(modifier.fillMaxWidth(), horizontalArrangement = Arrangement.Center, verticalAlignment = Alignment.CenterVertically) {
        IconAction(R.drawable.ic_left, "Предыдущий период", { onShift(shift - 1) }, tint = Ui.colors.soft)
        Row(
            Modifier.clip(FieldShape).clickable(onClickLabel = "Выбрать период") { open = true }.heightIn(min = 44.dp).padding(horizontal = 12.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            Text(Dates.range(data.billing.shifted(data.today, shift)), style = Ui.strong, color = Ui.colors.text)
            Icon(painterResource(R.drawable.ic_down), null, Modifier.size(18.dp), tint = Ui.colors.soft)
        }
        IconAction(R.drawable.ic_right, "Следующий период", { onShift(shift + 1) }, tint = Ui.colors.soft, enabled = shift < 0)
    }
    if (open) {
        ChoiceSheet(
            "Расчётный период", (0 downTo minOf(first, -1)).toList(), shift,
            label = { Dates.rangeFull(data.billing.shifted(data.today, it)) },
            onChoose = onShift, onClose = { open = false },
            hint = { if (it == 0) "Текущий" else null },
        )
    }
}
