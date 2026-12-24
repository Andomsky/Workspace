package app.exchequer.ui.settings

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.widget.Toast
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.core.content.FileProvider
import app.exchequer.R
import app.exchequer.data.Backup
import app.exchequer.data.BackupException
import app.exchequer.data.BackupFile
import app.exchequer.data.Csv
import app.exchequer.data.Keys
import app.exchequer.system.AutoBackup
import app.exchequer.system.readText
import app.exchequer.system.writeText
import app.exchequer.ui.Dates
import app.exchequer.ui.Ui
import app.exchequer.ui.actions
import app.exchequer.ui.ledger
import app.exchequer.ui.nav
import app.exchequer.ui.parts.AskDialog
import app.exchequer.ui.parts.BackBar
import app.exchequer.ui.parts.Divider
import app.exchequer.ui.parts.FieldRow
import app.exchequer.ui.parts.Page
import app.exchequer.ui.parts.Panel
import app.exchequer.ui.parts.SectionTitle
import app.exchequer.ui.parts.SwitchRow
import app.exchequer.ui.plural
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File
import java.time.LocalDateTime

/** Резервная копия, автокопия и выгрузка в таблицу. */
@Composable
fun DataScreen() {
    val data = ledger
    val nav = nav
    val actions = actions
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var problem by remember { mutableStateOf<String?>(null) }
    var restoring by remember { mutableStateOf<BackupFile?>(null) }

    fun toast(text: String) = Toast.makeText(context, text, Toast.LENGTH_LONG).show()
    fun attempt(block: suspend () -> Unit) {
        scope.launch {
            try {
                block()
            } catch (e: CancellationException) {
                throw e
            } catch (e: BackupException) {
                problem = e.message
            } catch (e: Exception) {
                // Файл лежит в чужом приложении: оно может ответить любой ошибкой, и падать из-за этого нельзя.
                problem = "Не получилось прочитать или записать файл. Проверьте, что он доступен, и повторите."
            }
        }
    }

    val saveBackup = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument(Backup.MIME)) { uri ->
        if (uri != null) attempt {
            context.writeText(uri, Backup.write(actions.repository.snapshot()))
            toast("Копия сохранена")
        }
    }
    val saveCsv = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument(Csv.MIME)) { uri ->
        if (uri != null) attempt {
            context.writeText(uri, Csv.write(data))
            toast("Таблица сохранена")
        }
    }
    val openBackup = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) attempt { restoring = withContext(Dispatchers.Default) { Backup.read(context.readText(uri)) } }
    }
    val pickFolder = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri ->
        if (uri != null) attempt {
            context.contentResolver.takePersistableUriPermission(uri, Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION)
            actions.repository.set(Keys.LAST_AUTO_BACKUP, "")
            actions.repository.set(Keys.BACKUP_FOLDER, uri)
            AutoBackup.runIfNeeded(context, actions.repository, data.today)
            toast("Автокопия включена")
        }
    }
    val folder = data.prefs.backupFolder
    val folderWorks by produceState(true, folder) { value = folder == null || withContext(Dispatchers.IO) { AutoBackup.open(context, folder) != null } }

    Page({ BackBar("Данные", nav::back) }) {
        Column(Modifier.verticalScroll(rememberScrollState()).padding(horizontal = 16.dp)) {
            SectionTitle("Резервная копия")
            Panel {
                FieldRow("Сохранить копию", icon = R.drawable.ic_download, hint = "Все счета, операции и настройки одним файлом", onClick = { saveBackup.launch(Backup.manualName(data.today)) })
                Divider()
                FieldRow("Отправить копию", icon = R.drawable.ic_share, hint = "В облако, на почту или в мессенджер", onClick = {
                    attempt { context.share(Backup.manualName(data.today), Backup.write(actions.repository.snapshot())) }
                })
                Divider()
                FieldRow("Восстановить из копии", icon = R.drawable.ic_backup, hint = "Заменит все данные в приложении", onClick = { openBackup.launch(arrayOf(Backup.MIME, "application/octet-stream", "text/plain")) })
            }
            SectionTitle("Автокопия")
            Panel {
                SwitchRow(
                    "Копия раз в день", folder != null, { on -> if (on) pickFolder.launch(null) else actions.set(Keys.BACKUP_FOLDER, "") },
                    hint = "В выбранную папку телефона, хранятся последние 7",
                )
                if (folder != null) {
                    Divider()
                    FieldRow("Папка", icon = R.drawable.ic_folder, value = if (folderWorks) folderName(folder) else "Недоступна", valueColor = if (folderWorks) Ui.colors.text else Ui.colors.expense, onClick = { pickFolder.launch(null) })
                    data.prefs.lastAutoBackup?.let {
                        Divider()
                        FieldRow("Последняя автокопия", value = Dates.relative(it, data.today))
                    }
                }
            }
            Text(
                if (folderWorks) "Папка переживёт удаление приложения, но не потерю телефона. Время от времени отправляйте копию в облако или на почту."
                else "Папку удалили или доступ к ней пропал. Нажмите на неё и выберите заново.",
                style = Ui.small, color = if (folderWorks) Ui.colors.soft else Ui.colors.expense, modifier = Modifier.padding(horizontal = 16.dp, vertical = 10.dp),
            )
            SectionTitle("Таблица")
            Panel {
                FieldRow(
                    "Выгрузить операции в CSV", icon = R.drawable.ic_table, hint = "Открывается в Excel и Google Таблицах. ${plural(data.operations.size, "операция", "операции", "операций")}",
                    onClick = { saveCsv.launch(Csv.name(data.today)) },
                )
            }
        }
    }
    problem?.let { AskDialog("Не получилось", it, yes = "Понятно", onYes = { problem = null }, onNo = { problem = null }, no = "Закрыть") }
    restoring?.let { file ->
        val made = runCatching { LocalDateTime.parse(file.createdAt).toLocalDate() }.getOrNull()
        AskDialog(
            "Восстановить данные?",
            "Копия${made?.let { " от ${Dates.full(it)}" }.orEmpty()}: ${plural(file.data.accounts.size, "счёт", "счёта", "счетов")}, ${plural(file.data.operations.size, "операция", "операции", "операций")}. " +
                "Она полностью заменит то, что сейчас в приложении. Если текущие данные нужны, сначала сохраните их копию.",
            yes = "Заменить", danger = true, onNo = { restoring = null },
            onYes = {
                restoring = null
                attempt {
                    actions.repository.replaceAll(file.data)
                    actions.repository.runDue(data.today)
                    toast("Данные восстановлены")
                }
            },
        )
    }
}

private fun folderName(uri: String): String = Uri.decode(uri).substringAfterLast(':').ifEmpty { "Память телефона" }

private suspend fun Context.share(name: String, text: String) {
    val file = withContext(Dispatchers.IO) {
        File(cacheDir, "share").apply { mkdirs() }.resolve(name).apply { writeText(text) }
    }
    val uri = FileProvider.getUriForFile(this, "$packageName.files", file)
    startActivity(
        Intent.createChooser(
            Intent(Intent.ACTION_SEND).setType(Backup.MIME).putExtra(Intent.EXTRA_STREAM, uri).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION), "Отправить копию",
        ),
    )
}
