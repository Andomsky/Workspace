package app.exchequer.ui.settings

import android.widget.Toast
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import app.exchequer.data.Backup
import app.exchequer.data.BackupException
import app.exchequer.data.BackupFile
import app.exchequer.system.readText
import app.exchequer.ui.Dates
import app.exchequer.ui.actions
import app.exchequer.ui.ledger
import app.exchequer.ui.parts.AskDialog
import app.exchequer.ui.plural
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.time.LocalDateTime

/**
 * Восстановление из копии: выбор файла, проверка, вопрос и замена данных.
 * Возвращает действие для кнопки. Повреждённый файл отвергается до того, как что-то изменится.
 */
@Composable
fun rememberRestore(): () -> Unit {
    val data = ledger
    val actions = actions
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var problem by remember { mutableStateOf<String?>(null) }
    var found by remember { mutableStateOf<BackupFile?>(null) }
    val picker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) scope.launch {
            try {
                val text = context.readText(uri)
                found = withContext(Dispatchers.Default) { Backup.read(text) }
            } catch (e: CancellationException) {
                throw e
            } catch (e: BackupException) {
                problem = e.message
            } catch (e: Exception) {
                // Файл отдаёт чужое приложение (диск, мессенджер): оно может ответить любой ошибкой.
                problem = "Файл не удалось прочитать. Проверьте, что он доступен, и повторите."
            }
        }
    }
    problem?.let { AskDialog("Не получилось", it, yes = "Понятно", onYes = { problem = null }, onNo = { problem = null }, no = "Закрыть") }
    found?.let { file ->
        val made = runCatching { LocalDateTime.parse(file.createdAt).toLocalDate() }.getOrNull()
        val replaces = if (data.accounts.isEmpty()) "" else " Она полностью заменит то, что сейчас в приложении. Если текущие данные нужны, сначала сохраните их копию."
        AskDialog(
            "Восстановить данные?",
            "Копия${made?.let { " от ${Dates.full(it)}" }.orEmpty()}: ${plural(file.data.accounts.size, "счёт", "счёта", "счетов")}, ${plural(file.data.operations.size, "операция", "операции", "операций")}.$replaces",
            yes = "Восстановить", danger = data.accounts.isNotEmpty(), onNo = { found = null },
            onYes = {
                found = null
                actions.act {
                    replaceAll(file.data)
                    runDue(today)
                    Toast.makeText(context.applicationContext, "Данные восстановлены", Toast.LENGTH_LONG).show()
                }
            },
        )
    }
    return { picker.launch(arrayOf(Backup.MIME, "application/octet-stream", "text/plain")) }
}
