package app.exchequer.ui

import android.Manifest
import android.content.Context
import android.content.res.Configuration
import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.annotation.DrawableRes
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.DrawerValue
import androidx.compose.material3.Icon
import androidx.compose.material3.ModalDrawerSheet
import androidx.compose.material3.ModalNavigationDrawer
import androidx.compose.material3.Text
import androidx.compose.material3.rememberDrawerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.navigation.NavDestination.Companion.hasRoute
import androidx.navigation.NavHostController
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.currentBackStackEntryAsState
import androidx.navigation.compose.rememberNavController
import androidx.navigation.toRoute
import app.exchequer.R
import app.exchequer.data.CategoryKind
import app.exchequer.data.Keys
import app.exchequer.data.Ledger
import app.exchequer.data.OpType
import app.exchequer.system.Notices
import app.exchequer.ui.accounts.AccountEditor
import app.exchequer.ui.accounts.AccountScreen
import app.exchequer.ui.accounts.AccountsScreen
import app.exchequer.ui.budgets.BudgetEditor
import app.exchequer.ui.budgets.BudgetsScreen
import app.exchequer.ui.categories.CategoriesScreen
import app.exchequer.ui.categories.CategoryEditor
import app.exchequer.ui.finance.CalendarScreen
import app.exchequer.ui.finance.FinanceScreen
import app.exchequer.ui.finance.SearchScreen
import app.exchequer.ui.operation.AddScreen
import app.exchequer.ui.operation.EditOperationScreen
import app.exchequer.ui.operation.EditPlanScreen
import app.exchequer.ui.operation.NewOperationScreen
import app.exchequer.ui.parts.AskDialog
import app.exchequer.ui.parts.CoversScreen
import app.exchequer.ui.parts.Curtain
import app.exchequer.ui.parts.LocalCurtain
import app.exchequer.ui.plans.PlansScreen
import app.exchequer.ui.settings.AppearanceScreen
import app.exchequer.ui.settings.BillingDayScreen
import app.exchequer.ui.settings.DataScreen
import app.exchequer.ui.settings.NumbersScreen
import app.exchequer.ui.settings.WidgetScreen
import kotlinx.coroutines.launch

/** Интерфейс русский независимо от языка телефона, включая системные календарь и подписи. */
fun Context.inRussian(): Context = createConfigurationContext(Configuration(resources.configuration).apply { setLocale(Dates.ru) })

/** Тема и данные, которые нужны любому экрану. */
@Composable
fun AppFrame(data: Ledger, actions: Actions, content: @Composable () -> Unit) {
    ExchequerTheme(data.prefs.colorTheme, data.prefs.theme) {
        CompositionLocalProvider(LocalLedger provides data, LocalActions provides actions, LocalCurtain provides remember { Curtain() }, content = content)
    }
}

private class AppNav(private val controller: NavHostController) : Nav {
    /** Второе быстрое нажатие приходит, когда экран уже уезжает: его пропускаем. */
    private val settled: Boolean get() = controller.currentBackStackEntry?.lifecycle?.currentState == Lifecycle.State.RESUMED

    override fun go(route: Route) {
        if (!settled) return
        controller.navigate(route) {
            launchSingleTop = true
            if (route in MAIN) {
                popUpTo<Route.Finance> { saveState = true }
                restoreState = true
            }
        }
    }

    override fun back() {
        if (settled && controller.previousBackStackEntry != null) controller.popBackStack()
    }

    override fun leaveAdding() {
        if (!controller.popBackStack<Route.Add>(inclusive = true)) controller.popBackStack()
    }

    companion object {
        val MAIN = setOf<Route>(Route.Finance, Route.Accounts, Route.Search, Route.Thanks)
    }
}

@Composable
fun AppRoot() {
    val data = ledger
    if (!data.prefs.started && data.accounts.isEmpty()) WelcomeScreen() else Shell()
    MissedMoney()
    AskNotifications()
}

@Composable
private fun Shell() {
    val controller = rememberNavController()
    val nav = remember(controller) { AppNav(controller) }
    val drawer = rememberDrawerState(DrawerValue.Closed)
    val scope = rememberCoroutineScope()
    val entry by controller.currentBackStackEntryAsState()
    val home = entry?.destination?.hasRoute<Route.Finance>() == true
    CompositionLocalProvider(LocalNav provides nav) {
        if (drawer.currentValue == DrawerValue.Open) CoversScreen()
        ModalNavigationDrawer(
            drawerContent = {
                Menu { route ->
                    scope.launch { drawer.close() }
                    nav.go(route)
                }
            },
            drawerState = drawer, gesturesEnabled = home || drawer.isOpen, scrimColor = Ui.colors.edge.copy(alpha = 0.5f),
        ) {
            Box(Modifier.fillMaxSize().background(Ui.colors.background)) {
                NavHost(
                    controller, Route.Finance, Modifier.fillMaxSize(),
                    enterTransition = { if (targetState.isMain() && initialState.isMain()) EnterTransition.None else slideInHorizontally(tween(260)) { it / 4 } + fadeIn(tween(200)) },
                    exitTransition = { if (targetState.isMain() && initialState.isMain()) ExitTransition.None else fadeOut(tween(160)) },
                    popEnterTransition = { if (targetState.isMain() && initialState.isMain()) EnterTransition.None else fadeIn(tween(200)) },
                    popExitTransition = { if (targetState.isMain() && initialState.isMain()) ExitTransition.None else slideOutHorizontally(tween(220)) { it / 4 } + fadeOut(tween(160)) },
                ) {
                    composable<Route.Finance> { MainPage(Route.Finance) { FinanceScreen { scope.launch { drawer.open() } } } }
                    composable<Route.Accounts> { MainPage(Route.Accounts) { AccountsScreen() } }
                    composable<Route.Search> { MainPage(Route.Search) { SearchScreen() } }
                    composable<Route.Thanks> { MainPage(Route.Thanks) { ThanksScreen() } }
                    composable<Route.Calendar> { CalendarScreen() }
                    composable<Route.Add> { it.toRoute<Route.Add>().let { r -> AddScreen(r.tab, r.toAccount) } }
                    composable<Route.NewOperation> { it.toRoute<Route.NewOperation>().let { r -> NewOperationScreen(if (r.income) OpType.INCOME else OpType.EXPENSE, r.categoryId) } }
                    composable<Route.EditOperation> { EditOperationScreen(it.toRoute<Route.EditOperation>().id) }
                    composable<Route.EditPlan> { EditPlanScreen(it.toRoute<Route.EditPlan>().id) }
                    composable<Route.AccountCard> { AccountScreen(it.toRoute<Route.AccountCard>().id) }
                    composable<Route.EditAccount> { AccountEditor(it.toRoute<Route.EditAccount>().id) }
                    composable<Route.Budgets> { BudgetsScreen() }
                    composable<Route.EditBudget> { BudgetEditor(it.toRoute<Route.EditBudget>().id) }
                    composable<Route.Categories> { CategoriesScreen(kindOf(it.toRoute<Route.Categories>().income)) }
                    composable<Route.EditCategory> { it.toRoute<Route.EditCategory>().let { r -> CategoryEditor(r.id, kindOf(r.income)) } }
                    composable<Route.Plans> { PlansScreen() }
                    composable<Route.BillingDay> { BillingDayScreen() }
                    composable<Route.Numbers> { NumbersScreen() }
                    composable<Route.WidgetSetup> { WidgetScreen() }
                    composable<Route.Appearance> { AppearanceScreen() }
                    composable<Route.DataTools> { DataScreen() }
                }
            }
        }
    }
}

private fun kindOf(income: Boolean) = if (income) CategoryKind.INCOME else CategoryKind.EXPENSE

private fun androidx.navigation.NavBackStackEntry.isMain() =
    listOf(Route.Finance::class, Route.Accounts::class, Route.Search::class, Route.Thanks::class).any { destination.hasRoute(it) }

/** Главный экран вместе с нижней панелью: она уезжает и появляется только вместе с ним. */
@Composable
private fun MainPage(tab: Route, content: @Composable () -> Unit) {
    Column(Modifier.fillMaxSize().background(Ui.colors.background)) {
        Box(Modifier.weight(1f)) { content() }
        BottomBar(tab, nav)
    }
}

/** Поиск, финансы, большой «+», счета, благодарность. */
@Composable
fun BottomBar(tab: Route, nav: Nav) {
    Box(Modifier.fillMaxWidth().background(Ui.colors.card)) {
        Box(Modifier.fillMaxWidth().height(1.dp).background(Ui.colors.line))
        Row(Modifier.fillMaxWidth().navigationBarsPadding().height(64.dp), verticalAlignment = Alignment.CenterVertically) {
            BarItem(R.drawable.ic_search, "Поиск", tab == Route.Search, Modifier.weight(1f)) { nav.go(Route.Search) }
            BarItem(R.drawable.ic_finance, "Финансы", tab == Route.Finance, Modifier.weight(1f)) { nav.go(Route.Finance) }
            Box(Modifier.weight(1.1f), contentAlignment = Alignment.Center) {
                Box(
                    Modifier.offset(y = (-14).dp).shadow(8.dp, CircleShape).size(64.dp).clip(CircleShape).background(Ui.colors.accent)
                        .clickable(role = Role.Button) { nav.go(Route.Add()) }.semantics { contentDescription = "Добавить операцию" },
                    contentAlignment = Alignment.Center,
                ) { Icon(painterResource(R.drawable.ic_plus), null, Modifier.size(32.dp), tint = Ui.colors.onAccent) }
            }
            BarItem(R.drawable.ic_accounts, "Счета", tab == Route.Accounts, Modifier.weight(1f)) { nav.go(Route.Accounts) }
            BarItem(R.drawable.ic_thanks, "Спасибо", tab == Route.Thanks, Modifier.weight(1f)) { nav.go(Route.Thanks) }
        }
    }
}

@Composable
private fun BarItem(@DrawableRes icon: Int, text: String, on: Boolean, modifier: Modifier, onClick: () -> Unit) {
    val ink = if (on) Ui.colors.accent else Ui.colors.soft
    Column(
        modifier.height(64.dp).clickable(role = Role.Tab, onClick = onClick).semantics { selected = on },
        horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center,
    ) {
        Icon(painterResource(icon), null, Modifier.size(23.dp), tint = ink)
        Text(text, style = Ui.tiny, color = ink, maxLines = 1, modifier = Modifier.padding(top = 3.dp))
    }
}

/** Боковое меню ☰. */
@Composable
fun Menu(onGo: (Route) -> Unit) {
    ModalDrawerSheet(Modifier.width(312.dp), drawerContainerColor = Ui.colors.background, windowInsets = androidx.compose.foundation.layout.WindowInsets(0)) {
        Column(Modifier.fillMaxHeight().verticalScroll(rememberScrollState()).statusBarsPadding().navigationBarsPadding().padding(bottom = 16.dp)) {
            Row(Modifier.padding(start = 6.dp, top = 8.dp, bottom = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                Image(painterResource(R.drawable.launcher_coin), null, Modifier.size(84.dp))
                Text("Exchequer", style = Ui.figure, color = Ui.colors.text)
            }
            MenuItem(R.drawable.ic_budget, "Бюджеты") { onGo(Route.Budgets) }
            MenuItem(R.drawable.ic_period, "Расчётный период") { onGo(Route.BillingDay) }
            MenuItem(R.drawable.ic_planned, "Запланированные операции") { onGo(Route.Plans) }
            MenuItem(R.drawable.ic_numbers, "Формат отображения чисел") { onGo(Route.Numbers) }
            MenuItem(R.drawable.ic_widget, "Виджет и шторка") { onGo(Route.WidgetSetup) }
            Box(Modifier.padding(horizontal = 20.dp, vertical = 8.dp).fillMaxWidth().height(1.dp).background(Ui.colors.line))
            MenuItem(R.drawable.ic_palette, "Оформление") { onGo(Route.Appearance) }
            MenuItem(R.drawable.ic_backup, "Данные: копия и таблица") { onGo(Route.DataTools) }
        }
    }
}

@Composable
private fun MenuItem(@DrawableRes icon: Int, text: String, onClick: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().clickable(onClick = onClick).height(56.dp).padding(horizontal = 22.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Icon(painterResource(icon), null, Modifier.size(22.dp), tint = Ui.colors.accent)
        Text(text, style = Ui.medium, color = Ui.colors.text, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

/** При входе сообщает о запланированных списаниях, на которые не хватило денег. */
@Composable
private fun MissedMoney() {
    val data = ledger
    val actions = actions
    if (data.alerts.isEmpty()) return
    val text = data.alerts.joinToString("\n\n") {
        "${Dates.full(it.date)} произошло списание по операции «${it.title}», однако на вашем счёте было недостаточно средств."
    }
    AskDialog("Не хватило средств", "$text\n\nПри необходимости внесите корректировки.", yes = "Понятно", no = null, onYes = { actions.act { clearAlerts() } }, onNo = { actions.act { clearAlerts() } })
}

/** Разрешение на уведомления просим один раз и только когда появилось о чём напоминать. */
@Composable
private fun AskNotifications() {
    val data = ledger
    val actions = actions
    val context = LocalContext.current
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { }
    val needed = Build.VERSION.SDK_INT >= 33 && data.scheduled.any { it.active } && !data.prefs.askedNotifications && !Notices.allowed(context)
    LaunchedEffect(needed) {
        if (needed) {
            actions.set(Keys.ASKED_NOTIFICATIONS, true)
            launcher.launch(Manifest.permission.POST_NOTIFICATIONS)
        }
    }
}
