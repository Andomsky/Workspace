package app.exchequer.ui

import app.exchequer.ui.accounts.AccountEditor
import app.exchequer.ui.accounts.AccountScreen
import app.exchequer.ui.accounts.AccountsScreen
import app.exchequer.ui.categories.CategoriesScreen
import app.exchequer.ui.categories.CategoryEditor
import app.exchequer.data.CategoryKind
import app.exchequer.data.Keys
import app.exchequer.ui.operation.AddScreen
import org.junit.Test

class AccountShots : ShotTest() {
    @Test fun accounts() { show { AccountsScreen() }; shot("accounts") }
    @Test fun accountsDark() { dark(); prefs(Keys.CHART_SPAN to "HALF_YEAR", Keys.ICON_STYLE to "TINTED"); show { AccountsScreen() }; shot("accounts-dark") }
    @Test fun credit() { val id = demo().accounts.first { it.name == "Кредитка" }.id; show { AccountScreen(id) }; shot("account-credit") }
    @Test fun all() { dark(); val id = demo().accounts.first { it.name == "Карта" }.id; show { AccountScreen(id) }; tap("Всё"); shot("account-all-dark") }
    @Test fun income() { val id = demo().accounts.first { it.name == "Наличные" }.id; show { AccountScreen(id) }; tap("Доходы"); shot("account-income") }
    @Test fun editor() { show { AccountEditor(0) }; shot("account-new") }
    @Test fun transfer() { val id = demo().accounts.first { it.name == "Кредитка" }.id; show { AddScreen(2, id) }; tap("Откуда"); shot("transfer-pick") }
    @Test fun categories() { show { CategoriesScreen(CategoryKind.EXPENSE) }; shot("categories") }
    @Test fun category() { dark(); show { CategoryEditor(demo().categories.first().id, CategoryKind.EXPENSE) }; shot("category-edit-dark") }
}
