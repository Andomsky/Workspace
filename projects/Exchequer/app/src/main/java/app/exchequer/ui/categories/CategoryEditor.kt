package app.exchequer.ui.categories

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import app.exchequer.R
import app.exchequer.data.Category
import app.exchequer.data.CategoryKind
import app.exchequer.data.CategoryStatus
import app.exchequer.data.Standard
import app.exchequer.data.status
import app.exchequer.ui.Ui
import app.exchequer.ui.actions
import app.exchequer.ui.ledger
import app.exchequer.ui.nav
import app.exchequer.ui.parts.AppBar
import app.exchequer.ui.parts.AskDialog
import app.exchequer.ui.parts.Badge
import app.exchequer.ui.parts.ColorRows
import app.exchequer.ui.parts.IconAction
import app.exchequer.ui.parts.IconGroups
import app.exchequer.ui.parts.InputRow
import app.exchequer.ui.parts.Page
import app.exchequer.ui.parts.Panel
import app.exchequer.ui.parts.SoftButton
import app.exchequer.ui.parts.recordSaver
import app.exchequer.ui.parts.rememberCloseGuard

/** Название, цвет и иконка категории. [id] = 0: новая. */
@Composable
fun CategoryEditor(id: Long, kind: CategoryKind) {
    val data = ledger
    val nav = nav
    val actions = actions
    val before = remember { data.category(id) ?: Category(kind = kind, name = "", color = Standard.palette[8], icon = "heart") }
    var draft by rememberSaveable(stateSaver = recordSaver<Category>()) { mutableStateOf(before) }
    var resetting by remember { mutableStateOf(false) }
    val ready = draft.name.isNotBlank()

    fun save() {
        actions.act { saveCategory(draft.copy(name = draft.name.trim())) }
        nav.back()
    }

    val close = rememberCloseGuard(draft != before, ready, ::save, nav::back)
    Page({
        AppBar(
            "Редактор категорий",
            left = { IconAction(R.drawable.ic_close, "Отмена", close) },
            right = { IconAction(R.drawable.ic_check, "Сохранить", ::save, tint = Ui.colors.accent, enabled = ready) },
        )
    }) {
        Column(Modifier.verticalScroll(rememberScrollState()).padding(bottom = 32.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Badge(draft.icon, draft.color, 112.dp, Modifier.align(Alignment.CenterHorizontally).padding(top = 8.dp))
            Panel(Modifier.padding(horizontal = 16.dp)) {
                InputRow("Название", draft.name, { draft = draft.copy(name = it) }, placeholder = "Например, Книги", maxLength = 40, style = Ui.title)
            }
            Text("Цвет", style = Ui.strong, color = Ui.colors.soft, modifier = Modifier.padding(start = 20.dp))
            ColorRows(draft.color, { draft = draft.copy(color = it) })
            IconGroups(draft.icon, draft.color, { draft = draft.copy(icon = it) })
            if (id != 0L && before.status != CategoryStatus.CUSTOM) {
                SoftButton("Сбросить категорию по умолчанию", { resetting = true }, Modifier.fillMaxWidth().padding(horizontal = 16.dp), R.drawable.ic_reset)
            }
        }
    }
    if (resetting) {
        val standard = Standard.of(before)
        AskDialog(
            "Сбросить категорию?", "Вернутся исходные название «${standard?.name}», цвет и иконка. История операций не изменится.",
            yes = "Сбросить", onNo = { resetting = false },
            onYes = {
                actions.act { resetCategory(before) }
                nav.back()
            },
        )
    }
}
