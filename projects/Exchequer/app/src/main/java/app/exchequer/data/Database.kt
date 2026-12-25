package app.exchequer.data

import android.content.Context
import androidx.room.Dao
import androidx.room.Database
import androidx.room.Insert
import androidx.room.OnConflictStrategy
import androidx.room.Query
import androidx.room.Room
import androidx.room.RoomDatabase
import androidx.room.TypeConverters
import androidx.room.Update
import androidx.room.migration.Migration
import androidx.sqlite.db.SupportSQLiteDatabase
import java.time.LocalDate

@Dao
interface LedgerDao {
    @Query("SELECT * FROM accounts ORDER BY sortOrder, id") suspend fun accounts(): List<Account>
    @Query("SELECT * FROM categories ORDER BY sortOrder, id") suspend fun categories(): List<Category>
    @Query("SELECT * FROM operations ORDER BY date, id") suspend fun operations(): List<Operation>
    @Query("SELECT * FROM budgets ORDER BY sortOrder, id") suspend fun budgets(): List<Budget>
    @Query("SELECT * FROM budget_rules ORDER BY validFrom, id") suspend fun rules(): List<BudgetRule>
    @Query("SELECT * FROM budget_categories") suspend fun links(): List<BudgetCategory>
    @Query("SELECT * FROM scheduled ORDER BY id") suspend fun scheduled(): List<Scheduled>
    @Query("SELECT * FROM alerts ORDER BY id") suspend fun alerts(): List<Alert>
    @Query("SELECT * FROM settings") suspend fun settings(): List<Setting>

    @Query("SELECT * FROM accounts WHERE id = :id") suspend fun account(id: Long): Account?
    @Query("SELECT * FROM categories WHERE standardKey = :key") suspend fun standardCategory(key: String): Category?
    @Query("SELECT * FROM operations WHERE id = :id") suspend fun operation(id: Long): Operation?
    @Query("SELECT * FROM operations WHERE parentId = :id") suspend fun childrenOf(id: Long): List<Operation>
    @Query("SELECT * FROM budgets WHERE id = :id") suspend fun budget(id: Long): Budget?
    @Query("SELECT * FROM budget_rules WHERE budgetId = :budgetId ORDER BY validFrom, id") suspend fun rulesOf(budgetId: Long): List<BudgetRule>
    @Query("SELECT * FROM budget_categories WHERE ruleId = :ruleId") suspend fun linksOf(ruleId: Long): List<BudgetCategory>

    @Insert suspend fun add(account: Account): Long
    @Insert suspend fun add(category: Category): Long
    @Insert suspend fun add(operation: Operation): Long
    @Insert suspend fun add(budget: Budget): Long
    @Insert suspend fun add(rule: BudgetRule): Long
    @Insert suspend fun add(scheduled: Scheduled): Long
    @Insert suspend fun add(alert: Alert): Long
    @Insert suspend fun addLinks(links: List<BudgetCategory>)

    @Update suspend fun update(account: Account)
    @Update suspend fun update(category: Category)
    @Update suspend fun updateCategories(categories: List<Category>)
    @Update suspend fun update(operation: Operation)
    @Update suspend fun update(budget: Budget)
    @Update suspend fun updateBudgets(budgets: List<Budget>)
    @Update suspend fun update(rule: BudgetRule)
    @Update suspend fun update(scheduled: Scheduled)

    @Query("DELETE FROM operations WHERE id = :id OR parentId = :id") suspend fun deleteOperation(id: Long)
    @Query("DELETE FROM scheduled WHERE id = :id") suspend fun deleteScheduled(id: Long)
    @Query("DELETE FROM alerts") suspend fun clearAlerts()

    @Query("DELETE FROM budget_categories WHERE ruleId IN (SELECT id FROM budget_rules WHERE budgetId = :budgetId AND validFrom >= :from)")
    suspend fun deleteLinksFrom(budgetId: Long, from: LocalDate)

    @Query("DELETE FROM budget_rules WHERE budgetId = :budgetId AND validFrom >= :from")
    suspend fun deleteRulesFrom(budgetId: Long, from: LocalDate)

    @Query("UPDATE scheduled SET active = 0 WHERE accountId = :accountId OR toAccountId = :accountId")
    suspend fun stopScheduledOf(accountId: Long)

    @Insert(onConflict = OnConflictStrategy.REPLACE) suspend fun set(setting: Setting)
    @Query("DELETE FROM settings WHERE `key` = :key") suspend fun unset(key: String): Int

    // Полная замена данных при восстановлении из копии.
    @Query("DELETE FROM accounts") suspend fun wipeAccounts()
    @Query("DELETE FROM categories") suspend fun wipeCategories()
    @Query("DELETE FROM operations") suspend fun wipeOperations()
    @Query("DELETE FROM budgets") suspend fun wipeBudgets()
    @Query("DELETE FROM budget_rules") suspend fun wipeRules()
    @Query("DELETE FROM budget_categories") suspend fun wipeLinks()
    @Query("DELETE FROM scheduled") suspend fun wipeScheduled()
    @Query("DELETE FROM settings WHERE `key` NOT IN (:keep)") suspend fun wipeSettings(keep: Set<String>)
    @Insert suspend fun addAccounts(items: List<Account>)
    @Insert suspend fun addCategories(items: List<Category>)
    @Insert suspend fun addOperations(items: List<Operation>)
    @Insert suspend fun addBudgets(items: List<Budget>)
    @Insert suspend fun addRules(items: List<BudgetRule>)
    @Insert suspend fun addScheduled(items: List<Scheduled>)
    @Insert suspend fun addAlerts(items: List<Alert>)
    @Insert(onConflict = OnConflictStrategy.REPLACE) suspend fun addSettings(items: List<Setting>)
}

@Database(
    entities = [
        Account::class, Category::class, Operation::class, Budget::class, BudgetRule::class,
        BudgetCategory::class, Scheduled::class, Alert::class, Setting::class,
    ],
    version = 2,
)
@TypeConverters(Converters::class)
abstract class AppDatabase : RoomDatabase() {
    abstract fun dao(): LedgerDao

    companion object {
        fun open(context: Context): AppDatabase =
            Room.databaseBuilder(context, AppDatabase::class.java, "exchequer.db").addMigrations(TO_2).build()

        /** Версия приложения 1.2: перерасход отделён от остатка, остаток можно передать, у удаления бюджета есть дата. */
        val TO_2 = object : Migration(1, 2) {
            override fun migrate(db: SupportSQLiteDatabase) {
                db.execSQL("ALTER TABLE budget_rules ADD COLUMN carryDebt INTEGER NOT NULL DEFAULT 0")
                // Раньше один тумблер переносил и остаток, и перерасход. У прежних бюджетов всё считается как раньше.
                db.execSQL("UPDATE budget_rules SET carryDebt = carryOver")
                db.execSQL("ALTER TABLE budget_rules ADD COLUMN passTo TEXT NOT NULL DEFAULT ''")
                db.execSQL("ALTER TABLE budget_rules ADD COLUMN onlyReceived INTEGER NOT NULL DEFAULT 0")
                db.execSQL("ALTER TABLE budgets ADD COLUMN archivedAt INTEGER")
                db.execSQL("INSERT OR REPLACE INTO settings (`key`, value) VALUES ('${Keys.RECOUNT_CARRY}', 'true')")
            }
        }

        /** Таблицы, из которых собирается снимок данных для экранов. */
        val TABLES = arrayOf(
            "accounts", "categories", "operations", "budgets", "budget_rules",
            "budget_categories", "scheduled", "alerts", "settings",
        )
    }
}
