package app.exchequer.ui

import app.exchequer.data.Keys
import app.exchequer.data.OpType
import app.exchequer.data.OperationDraft
import app.exchequer.data.Share
import app.exchequer.domain.rub
import app.exchequer.system.QuickAdd
import app.exchequer.ui.budgets.BudgetEditor
import app.exchequer.ui.budgets.BudgetsScreen
import app.exchequer.ui.plans.PlansScreen
import app.exchequer.ui.settings.AppearanceScreen
import app.exchequer.ui.settings.BillingDayScreen
import app.exchequer.ui.settings.DataScreen
import app.exchequer.ui.settings.WidgetScreen
import kotlinx.coroutines.runBlocking
import org.junit.Test

class SettingsShots : ShotTest() {
    @Test fun budgets() { show { BudgetsScreen() }; shot("budgets") }
    @Test fun budget() { show { BudgetEditor(2) }; shot("budget-edit"); tap("Только на остатках"); shot("budget-edit-lower") }
    @Test fun shares() {
        runBlocking {
            val plan = demo().engine.plans.first { it.budget.name == "Питание" }
            val to = listOf("Развлечения" to 20, "Одежда на год" to 55, "Всё остальное" to 25).map { (name, percent) -> Share(demo().engine.plans.first { it.budget.name == name }.budget.id, percent, locked = percent == 20) }
            repo.saveBudget(plan.budget, plan.rules.last().rule.copy(passTo = to), plan.rules.last().included, emptySet(), demo().billing)
        }
        show { BudgetEditor(1) }; tap("Вычитать перерасход"); shot("shares")
    }
    @Test fun sharesDark() {
        prefs(Keys.THEME to "DARK", Keys.COLOR_THEME to "GARNET")
        runBlocking {
            val plan = demo().engine.plans.first { it.budget.name == "Питание" }
            val to = listOf("Развлечения" to 20, "Одежда на год" to 45, "Всё остальное" to 35).map { (name, percent) -> Share(demo().engine.plans.first { it.budget.name == name }.budget.id, percent, locked = percent < 40) }
            repo.saveBudget(plan.budget, plan.rules.last().rule.copy(passTo = to), plan.rules.last().included, emptySet(), demo().billing)
        }
        show { BudgetEditor(1) }; tap("Вычитать перерасход"); shot("shares-dark")
    }
    @Test fun sharesWithSelf() {
        runBlocking {
            val plan = demo().engine.plans.first { it.budget.name == "Питание" }
            fun id(name: String) = demo().engine.plans.first { it.budget.name == name }.budget.id
            val to = listOf(Share(Share.SELF, 30, locked = true), Share(id("Развлечения"), 25), Share(id("Одежда на год"), 20, locked = true))
            repo.saveBudget(plan.budget, plan.rules.last().rule.copy(carryOver = true, passTo = to), plan.rules.last().included, emptySet(), demo().billing)
        }
        show { BudgetEditor(1) }; tap("Вычитать перерасход"); shot("shares-self")
    }
    @Test fun sharesBurnDark() {
        prefs(Keys.THEME to "DARK")
        runBlocking {
            val plan = demo().engine.plans.first { it.budget.name == "Питание" }
            fun id(name: String) = demo().engine.plans.first { it.budget.name == name }.budget.id
            val to = listOf(Share(id("Развлечения"), 40, locked = true), Share(id("Одежда на год"), 20), Share(id("Всё остальное"), 10, locked = true))
            repo.saveBudget(plan.budget, plan.rules.last().rule.copy(passTo = to), plan.rules.last().included, emptySet(), demo().billing)
        }
        show { BudgetEditor(1) }; tap("Вычитать перерасход"); shot("shares-burn-dark")
    }
    @Test fun sharesOnList() {
        runBlocking {
            val plan = demo().engine.plans.first { it.budget.name == "Питание" }
            val to = listOf("Одежда на год" to 60, "Развлечения" to 40).map { (name, percent) -> Share(demo().engine.plans.first { it.budget.name == name }.budget.id, percent) }
            repo.saveBudget(plan.budget, plan.rules.last().rule.copy(passTo = to), plan.rules.last().included, emptySet(), demo().billing)
        }
        show { BudgetsScreen() }; shot("shares-list")
    }
    @Test fun plans() { show { PlansScreen() }; shot("plans") }
    @Test fun billing() { show { BillingDayScreen() }; shot("billing-day") }
    @Test fun appearance() { show { AppearanceScreen() }; shot("appearance"); tap("Цветная иконка"); shot("appearance-lower") }
    @Test fun appearanceDark() { dark(); prefs(Keys.ICON_METAL to "BRASS", Keys.COLOR_THEME to "PORPHYRY"); show { AppearanceScreen() }; shot("appearance-dark") }
    @Test fun data() { dark(); show { DataScreen() }; shot("data-dark") }
    @Test fun widget() {
        runBlocking {
            val accounts = demo().accounts
            repo.save(OperationDraft(type = OpType.TRANSFER, date = TODAY, amount = 5_000.rub, accountId = accounts.first { it.name == "Карта" }.id, toAccountId = accounts.first { it.name == "Кредитка" }.id))
        }
        show { WidgetScreen() }; shot("widget-setup")
    }
    @Test fun quick() { show { QuickAdd(false, {}, {}, {}) }; "350".forEach { tap(it.toString()) }; shot("quick-add") }
    @Test fun menu() { show { Menu {} }; shot("menu") }
    @Test fun thanks() { show { ThanksScreen() }; shot("thanks"); tap("Лицензии"); shot("licenses") }
    @Test fun welcome() { show { WelcomeScreen() }; shot("welcome") }
}
