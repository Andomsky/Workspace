package app.exchequer.ui

import app.exchequer.data.Keys
import app.exchequer.ui.finance.CalendarScreen
import app.exchequer.ui.finance.FinanceScreen
import app.exchequer.ui.operation.AddScreen
import app.exchequer.ui.operation.NewOperationScreen
import app.exchequer.data.OpType
import org.junit.Test

class FinanceShots : ShotTest() {
    @Test fun pie() { show { FinanceScreen {} }; shot("finance-pie") }
    @Test fun columns() { prefs(Keys.CHART to "COLUMNS", Keys.FINANCE_TAB to "BUDGETS"); dark(); show { FinanceScreen {} }; shot("finance-columns-dark") }
    @Test fun pyramid() { prefs(Keys.CHART to "PYRAMID", Keys.FINANCE_TAB to "DAYS"); show { FinanceScreen {} }; shot("finance-pyramid") }
    @Test fun rings() { prefs(Keys.CHART_BY_BUDGETS to true, Keys.FINANCE_TAB to "BUDGETS"); show { FinanceScreen {} }; shot("finance-rings") }
    @Test fun calendar() { show { CalendarScreen() }; shot("calendar") }
    @Test fun add() { show { AddScreen(0, 0) }; shot("add-expense") }
    @Test fun operation() {
        val food = demo().categories.first { it.standardKey == "food" }.id
        show { NewOperationScreen(OpType.EXPENSE, food) }
        "1200".forEach { tap(it.toString()) }; tap("Плюс"); "350".forEach { tap(it.toString()) }
        shot("operation-new")
    }
}
