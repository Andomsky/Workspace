package app.exchequer.ui

import androidx.compose.runtime.Composable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.staticCompositionLocalOf
import kotlinx.serialization.Serializable

/** Адреса экранов. */
sealed interface Route {
    @Serializable data object Finance : Route
    @Serializable data object Accounts : Route
    @Serializable data object Search : Route
    @Serializable data object Thanks : Route
    @Serializable data object Calendar : Route

    /** Выбор категории или счетов для новой операции. [tab]: 0 расход, 1 доход, 2 перевод. [toAccount]: сразу погашение. */
    @Serializable data class Add(val tab: Int = 0, val toAccount: Long = 0) : Route
    @Serializable data class NewOperation(val income: Boolean, val categoryId: Long) : Route
    @Serializable data class EditOperation(val id: Long) : Route
    @Serializable data class EditPlan(val id: Long) : Route

    @Serializable data class AccountCard(val id: Long) : Route
    @Serializable data class EditAccount(val id: Long = 0) : Route

    @Serializable data object Budgets : Route
    @Serializable data class EditBudget(val id: Long = 0) : Route

    @Serializable data class Categories(val income: Boolean) : Route
    @Serializable data class EditCategory(val id: Long = 0, val income: Boolean = false) : Route

    @Serializable data object Plans : Route
    @Serializable data object BillingDay : Route
    @Serializable data object Numbers : Route
    @Serializable data object WidgetSetup : Route
    @Serializable data object Appearance : Route
    @Serializable data object DataTools : Route
}

interface Nav {
    fun go(route: Route)
    fun back()

    /** Закрывает весь ввод операции и возвращает туда, откуда его начали. */
    fun leaveAdding()
}

val LocalNav = staticCompositionLocalOf<Nav> { error("Нет навигации") }
val nav: Nav @Composable @ReadOnlyComposable get() = LocalNav.current
