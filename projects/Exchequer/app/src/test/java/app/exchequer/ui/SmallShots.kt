package app.exchequer.ui

import android.app.Application
import app.exchequer.data.CategoryKind
import app.exchequer.data.Keys
import app.exchequer.data.OpType
import app.exchequer.system.QuickAdd
import app.exchequer.ui.accounts.AccountScreen
import app.exchequer.ui.accounts.AccountsScreen
import app.exchequer.ui.budgets.BudgetEditor
import app.exchequer.ui.categories.CategoriesScreen
import app.exchequer.ui.finance.FinanceScreen
import app.exchequer.ui.operation.AddScreen
import app.exchequer.ui.operation.NewOperationScreen
import org.junit.Before
import org.junit.Test
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

/** Маленький телефон с крупным шрифтом: проверяем, что ничего не обрезается. */
@Config(sdk = [35], qualifiers = "ru-rRU-w360dp-h640dp-xhdpi", application = Application::class)
class SmallShots : ShotTest() {
    @Before fun bigFont() = RuntimeEnvironment.setFontScale(1.3f)

    @Test fun finance() { show { FinanceScreen {} }; shot("small-finance") }
    @Test fun pyramid() { prefs(Keys.CHART to "PYRAMID", Keys.FINANCE_TAB to "BUDGETS"); show { FinanceScreen {} }; shot("small-pyramid") }
    @Test fun accounts() { show { AccountsScreen() }; shot("small-accounts") }
    @Test fun account() { val id = demo().accounts.first { it.name == "Кредитка" }.id; show { AccountScreen(id) }; shot("small-account") }
    @Test fun add() { show { AddScreen(0, 0) }; shot("small-add") }
    @Test fun operation() { val id = demo().categories.first().id; show { NewOperationScreen(OpType.EXPENSE, id) }; shot("small-operation") }
    @Test fun quick() { show { QuickAdd(false, {}, {}, {}) }; tap("5"); shot("small-quick") }
    @Test fun budget() { show { BudgetEditor(2) }; tap("Все невыбранные категории"); shot("small-budget") }
    @Test fun categories() { show { CategoriesScreen(CategoryKind.EXPENSE) }; shot("small-categories") }
}
