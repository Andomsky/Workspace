package app.exchequer.ui.parts

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.dp
import app.exchequer.ui.Ui
import kotlinx.serialization.json.Json
import kotlinx.serialization.serializer

/** Хранит черновик записи при повороте экрана. */
inline fun <reified T : Any> recordSaver(): Saver<T, String> =
    Saver(save = { Json.encodeToString(serializer<T>(), it) }, restore = { Json.decodeFromString(serializer<T>(), it) })

/** Кнопка сохранения: пока чего-то не хватает, она называет это и ведёт к полю. */
@Composable
fun StepButton(ready: String, onReady: () -> Unit, missing: Pair<String, () -> Unit>? = null) {
    if (missing == null) {
        MainButton(ready, onReady)
    } else {
        Box(
            Modifier.fillMaxWidth().height(54.dp).clip(FieldShape).background(Ui.colors.inset).clickable(onClick = missing.second),
            contentAlignment = Alignment.Center,
        ) { Text(missing.first, style = Ui.strong, color = Ui.colors.soft) }
    }
}

/**
 * Выход из редактора: если есть изменения, спрашивает, сохранять ли их.
 * Возвращает действие для крестика, тот же вопрос задаётся и на системную кнопку «Назад».
 */
@Composable
fun rememberCloseGuard(changed: Boolean, canSave: Boolean, onSave: () -> Unit, onLeave: () -> Unit): () -> Unit {
    var asking by remember { mutableStateOf(false) }
    BackHandler(enabled = changed) { asking = true }
    if (asking) {
        AskDialog(
            "Сохранить изменения?", if (canSave) "Вы изменили данные, но не сохранили их." else "Заполнены не все поля, поэтому сохранить пока нельзя.",
            yes = if (canSave) "Сохранить" else "Дополнить", no = "Не сохранять",
            onYes = {
                asking = false
                if (canSave) onSave()
            },
            onNo = {
                asking = false
                onLeave()
            },
            onDismiss = { asking = false },
        )
    }
    return { if (changed) asking = true else onLeave() }
}
