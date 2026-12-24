package app.exchequer.ui

import app.exchequer.system.QuickAdd
import app.exchequer.ui.budgets.BudgetEditor
import app.exchequer.ui.budgets.BudgetsScreen
import app.exchequer.ui.plans.PlansScreen
import app.exchequer.ui.settings.AppearanceScreen
import app.exchequer.ui.settings.BillingDayScreen
import app.exchequer.ui.settings.DataScreen
import app.exchequer.ui.settings.WidgetScreen
import org.junit.Test

class SettingsShots : ShotTest() {
    @Test fun budgets() { show { BudgetsScreen() }; shot("budgets") }
    @Test fun budget() { show { BudgetEditor(2) }; shot("budget-edit"); tap("Все невыбранные категории"); shot("budget-edit-lower") }
    @Test fun plans() { show { PlansScreen() }; shot("plans") }
    @Test fun billing() { show { BillingDayScreen() }; shot("billing-day") }
    @Test fun appearance() { show { AppearanceScreen() }; shot("appearance") }
    @Test fun data() { dark(); show { DataScreen() }; shot("data-dark") }
    @Test fun widget() { show { WidgetScreen() }; shot("widget-setup") }
    @Test fun quick() { show { QuickAdd(false, {}, {}, {}) }; "350".forEach { tap(it.toString()) }; shot("quick-add") }
    @Test fun menu() { show { Menu {} }; shot("menu") }
    @Test fun thanks() { show { ThanksScreen() }; shot("thanks"); tap("Лицензии"); shot("licenses") }
    @Test fun welcome() { show { WelcomeScreen() }; shot("welcome") }
}
