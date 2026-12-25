package app.exchequer.data

import android.content.Context
import android.database.sqlite.SQLiteDatabase
import androidx.test.core.app.ApplicationProvider
import app.exchequer.domain.d
import app.exchequer.domain.rub
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.cancel
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.io.File

/** База, созданная старой версией приложения, открывается новой, и в ней ничего не теряется. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [26, 35], application = android.app.Application::class)
class MigrationTest {
    private val context: Context get() = ApplicationProvider.getApplicationContext()

    /** Собирает базу версии [version] по сохранённой схеме: ровно такую, как на телефоне владельца. */
    private fun old(version: Int, fill: SQLiteDatabase.() -> Unit) {
        val file = context.getDatabasePath("exchequer.db").also { it.parentFile!!.mkdirs(); it.delete() }
        val schema = Json.parseToJsonElement(File("schemas/${AppDatabase::class.java.name}/$version.json").readText()).jsonObject.getValue("database").jsonObject
        SQLiteDatabase.openOrCreateDatabase(file, null).use { db ->
            for (entity in schema.getValue("entities").jsonArray.map { it.jsonObject }) {
                val table = entity.getValue("tableName").jsonPrimitive.content
                fun sql(text: String) = text.replace("\${TABLE_NAME}", table)
                db.execSQL(sql(entity.getValue("createSql").jsonPrimitive.content))
                entity["indices"]?.jsonArray?.forEach { db.execSQL(sql(it.jsonObject.getValue("createSql").jsonPrimitive.content)) }
            }
            schema.getValue("setupQueries").jsonArray.forEach { db.execSQL(it.jsonPrimitive.content) }
            db.version = version
            db.fill()
        }
    }

    @Test fun `с версии 1 на 2`() = runBlocking {
        val day = d("1.12.2026").toEpochDay()
        old(1) {
            execSQL("INSERT INTO accounts (id, type, name, icon, color, currency, note, initialBalance, initialInterest, creditLimit, loanAmount, loanRate, inTotalBalance, inAssets, inExpenses, archived, sortOrder) VALUES (1, 'DEBIT', 'Карта', 'cards', 0, 'RUB', '', 5000000, 0, 0, 0, '', 1, 1, 1, 0, 0)")
            execSQL("INSERT INTO categories (id, kind, name, color, icon, archived, sortOrder) VALUES (7, 'EXPENSE', 'Еда', 0, 'basket', 0, 0)")
            execSQL("INSERT INTO operations (id, type, date, amount, accountId, interestPart, categoryId, note) VALUES (3, 'EXPENSE', $day, 12345, 1, 0, 7, 'Рынок')")
            execSQL("INSERT INTO budgets (id, name, note, currency, startDate, archived, sortOrder) VALUES (1, 'С переносом', '', 'RUB', $day, 0, 0), (2, 'Без переноса', '', 'RUB', $day, 1, 1)")
            execSQL("INSERT INTO budget_rules (id, budgetId, validFrom, active, amount, cycle, customDays, carryOver, allUnselected) VALUES (10, 1, $day, 1, 3000000, 'MONTH', 30, 1, 0), (11, 2, $day, 1, 700, 'DAY', 30, 0, 1)")
            execSQL("INSERT INTO budget_categories (ruleId, categoryId, excluded) VALUES (10, 7, 0)")
            execSQL("INSERT INTO settings (`key`, value) VALUES ('number_style', 'PLAIN_DOT')")
        }
        val db = AppDatabase.open(context)
        val dao = db.dao()
        assertEquals("операция цела", listOf(123_45L to "Рынок"), dao.operations().map { it.amount to it.note })
        assertEquals("Карта", dao.accounts().single().name)
        val (carry, plain) = dao.rules()
        assertEquals("прежний перенос по-прежнему касается и остатка, и перерасхода", true to true, carry.carryOver to carry.carryDebt)
        assertEquals(false to false, plain.carryOver to plain.carryDebt)
        assertEquals(listOf(30_000.rub, 700L), dao.rules().map { it.ownLimit })
        assertEquals("передачи остатка в старой версии не было", listOf(emptyList<Share>(), emptyList()), dao.rules().map { it.passTo })
        assertEquals(listOf(null, null), dao.budgets().map { it.archivedAt })
        assertEquals(mapOf("number_style" to "PLAIN_DOT", Keys.RECOUNT_CARRY to "true"), dao.settings().associate { it.key to it.value })
        db.close()
    }

    @Test fun `после обновления дневной перенос считает и прошедшие дни`() = runBlocking {
        val (first, today) = d("1.12.2026") to d("24.12.2026")
        old(1) {
            execSQL("INSERT INTO categories (id, kind, name, color, icon, archived, sortOrder) VALUES (7, 'EXPENSE', 'Еда', 0, 'basket', 0, 0)")
            execSQL("INSERT INTO budgets (id, name, note, currency, startDate, archived, sortOrder) VALUES (1, 'День', '', 'RUB', ${first.toEpochDay()}, 0, 0)")
            for ((id, from, carry) in listOf(Triple(10, first, 0), Triple(11, today, 1))) {
                execSQL("INSERT INTO budget_rules (id, budgetId, validFrom, active, amount, cycle, customDays, carryOver, allUnselected) VALUES ($id, 1, ${from.toEpochDay()}, 1, 100000, 'DAY', 30, $carry, 0)")
                execSQL("INSERT INTO budget_categories (ruleId, categoryId, excluded) VALUES ($id, 7, 0)")
            }
        }
        val db = AppDatabase.open(context)
        val scope = CoroutineScope(Dispatchers.Default)
        val repo = Repository(db, scope, today)
        repo.prepare()
        val data = Ledger(repo.snapshot(), today)
        assertEquals("24 дня по тысяче", 24_000.rub, data.engine.view(data.engine.plans.single(), data.period)!!.cycle.limit)
        scope.cancel()
        db.close()
    }
}
