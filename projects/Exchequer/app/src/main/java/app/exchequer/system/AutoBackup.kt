package app.exchequer.system

import android.content.Context
import android.net.Uri
import androidx.documentfile.provider.DocumentFile
import app.exchequer.data.Backup
import app.exchequer.data.BackupException
import app.exchequer.data.Keys
import app.exchequer.data.Prefs
import app.exchequer.data.Repository
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import java.io.IOException
import java.time.LocalDate

/** Раз в день кладёт копию в папку, которую выбрал пользователь, и хранит последние семь. */
object AutoBackup {
    private const val KEEP = 7
    private val lock = Mutex()

    /** Вызовов может быть несколько почти сразу (запуск, вход, будильник), копия нужна одна. */
    suspend fun runIfNeeded(context: Context, repository: Repository, today: LocalDate) = lock.withLock {
        val tables = repository.snapshot()
        val prefs = Prefs(tables.settings.associate { it.key to it.value })
        val folder = prefs.backupFolder ?: return@withLock
        if (prefs.lastAutoBackup == today) return@withLock
        val done = withContext(Dispatchers.IO) {
            try {
                val dir = open(context, folder) ?: return@withContext false
                val name = Backup.autoName(today)
                val file = dir.findFile(name) ?: dir.createFile(Backup.MIME, name) ?: return@withContext false
                context.contentResolver.openOutputStream(file.uri, "wt")?.use { it.write(Backup.write(tables).toByteArray()) } ?: return@withContext false
                dir.listFiles().filter { it.name.orEmpty().startsWith(Backup.AUTO_PREFIX) }.sortedByDescending { it.name }.drop(KEEP).forEach { it.delete() }
                true
            } catch (e: IOException) {
                false
            } catch (e: SecurityException) {
                false
            } catch (e: IllegalArgumentException) {
                false
            }
        }
        // При неудаче дату не ставим: следующая попытка будет при следующем входе.
        if (done) repository.set(Keys.LAST_AUTO_BACKUP, today)
    }

    /** null, если папку удалили или доступ к ней отозван. */
    fun open(context: Context, folder: String): DocumentFile? =
        DocumentFile.fromTreeUri(context, Uri.parse(folder))?.takeIf { it.isDirectory && it.canWrite() }
}

private const val MAX_BACKUP_BYTES = 100L * 1024 * 1024

suspend fun Context.writeText(uri: Uri, text: String) = withContext(Dispatchers.IO) {
    contentResolver.openOutputStream(uri, "wt")?.use { it.write(text.toByteArray()) } ?: throw IOException("Файл недоступен")
}

suspend fun Context.readText(uri: Uri): String = withContext(Dispatchers.IO) {
    val size = contentResolver.openAssetFileDescriptor(uri, "r")?.use { it.length } ?: 0
    if (size > MAX_BACKUP_BYTES) throw BackupException("Файл слишком большой для резервной копии.")
    contentResolver.openInputStream(uri)?.use { it.readBytes().decodeToString() } ?: throw IOException("Файл недоступен")
}
