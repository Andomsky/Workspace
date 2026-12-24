package app.exchequer.ui.categories

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.scrollBy
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import app.exchequer.R
import app.exchequer.data.Category
import app.exchequer.data.CategoryKind
import app.exchequer.data.CategoryStatus
import app.exchequer.data.Standard
import app.exchequer.data.status
import app.exchequer.ui.Route
import app.exchequer.ui.Ui
import app.exchequer.ui.actions
import app.exchequer.ui.ledger
import app.exchequer.ui.nav
import app.exchequer.ui.parts.AskDialog
import app.exchequer.ui.parts.BackBar
import app.exchequer.ui.parts.Badge
import app.exchequer.ui.parts.BottomArea
import app.exchequer.ui.parts.IconAction
import app.exchequer.ui.parts.Page
import app.exchequer.ui.parts.Panel
import app.exchequer.ui.parts.SectionTitle
import app.exchequer.ui.parts.Segments
import app.exchequer.ui.parts.SoftButton
import app.exchequer.ui.parts.TextAction

private val ROW = 64.dp

/** Список категорий: удаление, правка и порядок. Открывается на той вкладке, откуда пришли. */
@Composable
fun CategoriesScreen(start: CategoryKind) {
    val data = ledger
    val nav = nav
    val actions = actions
    var kind by rememberSaveable { mutableStateOf(start) }
    var menu by remember { mutableStateOf(false) }
    var resetting by remember { mutableStateOf(false) }
    var deleting by remember { mutableStateOf<Category?>(null) }
    val stored = data.categories(kind)
    val archived = data.categories.filter { it.kind == kind && it.archived }

    // Порядок меняется сразу под пальцем, а в базу пишется, когда строку отпустили.
    var shown by remember(stored) { mutableStateOf(stored) }
    var dragged by remember { mutableStateOf<Long?>(null) }
    var offset by remember { mutableFloatStateOf(0f) }
    val list = rememberLazyListState()
    val row = with(LocalDensity.current) { ROW.toPx() }

    fun settle() {
        val id = dragged ?: return
        while (true) {
            val i = shown.indexOfFirst { it.id == id }
            val j = if (offset > row / 2) i + 1 else if (offset < -row / 2) i - 1 else i
            if (j == i || j !in shown.indices) break
            shown = shown.toMutableList().apply { add(j, removeAt(i)) }
            offset -= (j - i) * row
        }
    }

    // У края экрана список прокручивается сам, пока строку держат.
    val current by rememberUpdatedState(::settle)
    LaunchedEffect(dragged) {
        val id = dragged ?: return@LaunchedEffect
        while (true) {
            withFrameNanos { }
            val item = list.layoutInfo.visibleItemsInfo.firstOrNull { it.key == id } ?: continue
            val top = item.offset + offset
            val step = when {
                top < list.layoutInfo.viewportStartOffset + row / 4 -> -row / 8
                top + item.size > list.layoutInfo.viewportEndOffset - row / 4 -> row / 8
                else -> 0f
            }
            if (step != 0f) {
                offset += list.scrollBy(step)
                current()
            }
        }
    }

    Page(
        bar = {
            BackBar("Редактор категорий", nav::back) {
                Box {
                    IconAction(R.drawable.ic_settings, "Сброс категорий", { menu = true })
                    DropdownMenu(menu, { menu = false }, containerColor = Ui.colors.card) {
                        DropdownMenuItem(
                            text = { Text("Сбросить категории по умолчанию", style = Ui.medium, color = Ui.colors.text) },
                            leadingIcon = { Icon(painterResource(R.drawable.ic_reset), null, Modifier.size(20.dp), tint = Ui.colors.accent) },
                            onClick = { menu = false; resetting = true },
                        )
                    }
                }
            }
        },
        bottom = { BottomArea { SoftButton("Добавить категорию", { nav.go(Route.EditCategory(income = kind == CategoryKind.INCOME)) }, Modifier.fillMaxWidth(), R.drawable.ic_plus) } },
    ) {
        Segments(listOf(CategoryKind.EXPENSE to "Расходы", CategoryKind.INCOME to "Доходы"), kind, { kind = it }, Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp))
        LazyColumn(state = list, contentPadding = PaddingValues(bottom = 24.dp)) {
            itemsIndexed(shown, key = { _, it -> it.id }) { _, category ->
                val lifted = category.id == dragged
                Row(
                    Modifier.then(if (lifted) Modifier.zIndex(1f).graphicsLayer { translationY = offset; shadowElevation = 8.dp.toPx() } else Modifier.animateItem())
                        .fillMaxWidth().height(ROW).background(if (lifted) Ui.colors.card else Ui.colors.background).padding(horizontal = 4.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    // Категория процентов нужна самому приложению, поэтому минуса у неё нет.
                    IconAction(R.drawable.ic_remove, "Удалить ${category.name}", { deleting = category }, tint = Ui.colors.expense, enabled = category.standardKey != Standard.FEES)
                    Row(
                        Modifier.weight(1f).heightIn(min = ROW).clickable { nav.go(Route.EditCategory(category.id)) },
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Badge(category.icon, category.color, 42.dp)
                        Column(Modifier.padding(start = 12.dp)) {
                            Text(category.name, style = Ui.medium, color = Ui.colors.text, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            category.status.text?.let { Text(it, style = Ui.tiny, color = Ui.colors.soft) }
                        }
                    }
                    IconAction(R.drawable.ic_edit, "Изменить ${category.name}", { nav.go(Route.EditCategory(category.id)) }, tint = Ui.colors.soft)
                    Box(
                        Modifier.size(48.dp).semantics { contentDescription = "Переместить ${category.name}" }.pointerInput(category.id) {
                            detectDragGestures(
                                onDragStart = { dragged = category.id; offset = 0f },
                                onDrag = { change, amount -> change.consume(); offset += amount.y; settle() },
                                onDragEnd = {
                                    actions.act { reorderCategories(shown.map { it.id }) }
                                    dragged = null
                                },
                                onDragCancel = { dragged = null; shown = stored },
                            )
                        },
                        contentAlignment = Alignment.Center,
                    ) { Icon(painterResource(R.drawable.ic_drag), null, Modifier.size(22.dp), tint = Ui.colors.soft) }
                }
            }
            if (archived.isNotEmpty()) {
                item(key = "archive") {
                    Column(Modifier.padding(horizontal = 16.dp)) {
                        SectionTitle("Архив")
                        Panel {
                            for (category in archived) {
                                Row(Modifier.padding(start = 14.dp, end = 4.dp, top = 4.dp, bottom = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                                    Badge(category.icon, category.color, 36.dp, off = true)
                                    Text(category.name, style = Ui.medium, color = Ui.colors.soft, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f).padding(start = 12.dp))
                                    TextAction("Вернуть", { actions.act { setCategoryArchived(category, false) } })
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    deleting?.let { category ->
        AskDialog(
            "Удалить категорию «${category.name}»?", "Прошлые операции останутся в истории с пометкой «архивная категория». Вернуть её можно из архива внизу списка.",
            yes = "Удалить", danger = true, onNo = { deleting = null },
            onYes = {
                actions.act { setCategoryArchived(category, true) }
                deleting = null
            },
        )
    }
    if (resetting) {
        AskDialog(
            "Сбросить категории?", "Стандартным категориям вернутся исходные названия, цвета, иконки и порядок, удалённые появятся снова. Свои категории и история операций не изменятся.",
            yes = "Сбросить", onNo = { resetting = false },
            onYes = {
                actions.act { resetStandardCategories() }
                resetting = false
            },
        )
    }
}

val CategoryStatus.text: String?
    get() = when (this) {
        CategoryStatus.STANDARD -> null
        CategoryStatus.EDITED -> "(отредактировано)"
        CategoryStatus.CUSTOM -> "(custom)"
    }
