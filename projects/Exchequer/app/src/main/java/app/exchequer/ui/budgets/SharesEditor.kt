package app.exchequer.ui.budgets

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Slider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.geometry.toRect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.exchequer.R
import app.exchequer.data.Budget
import app.exchequer.data.BudgetRule
import app.exchequer.data.Ledger
import app.exchequer.data.Share
import app.exchequer.domain.BudgetPlan
import app.exchequer.domain.NBSP
import app.exchequer.domain.evenly
import app.exchequer.domain.given
import app.exchequer.domain.main
import app.exchequer.domain.most
import app.exchequer.domain.moved
import app.exchequer.ui.Ui
import app.exchequer.ui.ledger
import app.exchequer.ui.parts.ChoiceRow
import app.exchequer.ui.parts.Divider
import app.exchequer.ui.parts.FieldRow
import app.exchequer.ui.parts.IconAction
import app.exchequer.ui.parts.LockButton
import app.exchequer.ui.parts.MainButton
import app.exchequer.ui.parts.Padlock
import app.exchequer.ui.parts.Panel
import app.exchequer.ui.parts.Segments
import app.exchequer.ui.parts.Sheet
import app.exchequer.ui.plural
import kotlin.math.roundToInt

/** Кому уходит остаток бюджета [budget] и, если получателей несколько, как он делится. [own]: категории самого бюджета. */
@Composable
fun ShareRows(budget: Budget, rule: BudgetRule, own: Set<Long>, onChange: (List<Share>) -> Unit, onPick: () -> Unit) {
    val data = ledger
    val shares = rule.passTo
    val plans = data.engine.plans.associateBy { it.budget.id }
    fun name(share: Share) = if (share.budgetId == Share.SELF) "Себе" else plans.getValue(share.budgetId).budget.name
    val others = shares.filter { it.budgetId != Share.SELF }
    // Доля 0 % не мешает получателю быть в строю: её просто ещё не настроили.
    val alive = data.engine.heirs(budget, rule.copy(passTo = shares.map { Share(it.budgetId) })).map { it.budgetId }
    val nobody = others.none { it.budgetId in alive }
    val byPercent = shares.size > 1 && shares.all { it.percent != null }
    // Доли в начале движения. Остальные считаются от них, поэтому ползунок, возвращённый на место, возвращает всех.
    var start by remember { mutableStateOf<List<Share>?>(null) }

    FieldRow(
        "Кому", value = if (others.size == 1) name(others.single()) else plural(others.size, "бюджет", "бюджета", "бюджетов"),
        valueColor = if (nobody) Ui.colors.expense else Ui.colors.soft,
        hint = if (nobody) "Удалён или закончился: остаток никому не достанется" else others.joinToString(transform = ::name).takeIf { others.size > 1 },
        onClick = onPick,
    )
    if (shares.size < 2) return
    Segments(
        listOf(false to "Поровну", true to "По процентам"), byPercent,
        // Повторное нажатие на выбранное не должно сбрасывать настроенные доли.
        { if (it != byPercent) onChange(if (it) shares.evenly() else shares.map { share -> Share(share.budgetId) }) },
        Modifier.fillMaxWidth().padding(horizontal = 16.dp),
    )
    val burns = 100 - shares.given
    for (share in shares) {
        val id = share.budgetId
        val lost = id !in alive
        if (share.percent == null && !lost) continue
        val plan = plans[id]
        ShareRow(
            name(share), if (plan == null) own else data.engine.categoriesOf(plan, plan.ruleAt(data.today), data.today), share, shares.most(id), burns, lost,
            onMove = { value -> onChange((start ?: shares.also { start = it }).moved(id, value)) },
            onDone = { start = null },
            onStep = { value -> onChange(shares.moved(id, value)) },
            onLock = { onChange(shares.map { if (it == share) it.copy(locked = !it.locked) else it }) },
        )
    }
    if (burns > 0) {
        Row(Modifier.padding(start = 16.dp, end = 16.dp, top = 12.dp), horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
            val (back, ink) = Ui.colors.expense to Ui.colors.card
            Canvas(Modifier.size(20.dp)) { alarm(center, back, ink) }
            Text("Сгорит $burns$NBSP%: остальные доли закреплены, и недостающее никто не получит.", style = Ui.small, color = Ui.colors.expense)
        }
    }
    val main = shares.filter { it.budgetId in alive }.main
    Text(
        when (main?.budgetId) {
            null -> "Получать некому: остаток никому не достанется."
            Share.SELF -> "Делится целыми, без копеек. Копейки и остаток от округления останутся здесь."
            else -> "Делится целыми, без копеек. Копейки и остаток от округления получит «${name(main)}»."
        },
        style = Ui.small, color = Ui.colors.soft, modifier = Modifier.padding(horizontal = 16.dp, vertical = 12.dp),
    )
}

/** Одна доля. [most]: до скольких процентов её можно поднять, [burns]: сколько процентов сгорит, [lost]: получатель выбыл. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun ShareRow(
    name: String, categories: Set<Long>, share: Share, most: Int, burns: Int, lost: Boolean,
    onMove: (Int) -> Unit, onDone: () -> Unit, onStep: (Int) -> Unit, onLock: () -> Unit,
) {
    val percent = share.percent
    Column(Modifier.fillMaxWidth().padding(top = 12.dp)) {
        Row(Modifier.padding(horizontal = 16.dp), verticalAlignment = Alignment.CenterVertically) {
            BudgetBadge(categories, 34.dp, off = lost)
            Column(Modifier.weight(1f).padding(horizontal = 12.dp)) {
                Text(name, style = Ui.medium, color = if (lost) Ui.colors.soft else Ui.colors.text, maxLines = 1, overflow = TextOverflow.Ellipsis)
                if (lost) Text("Удалён или закончился, его долю поделят остальные", style = Ui.small, color = Ui.colors.expense)
                else if (share.budgetId == Share.SELF) Text("Останется в этом бюджете", style = Ui.small, color = Ui.colors.soft)
            }
            if (percent != null) Text("$percent$NBSP%", style = Ui.strong, color = Ui.colors.text)
        }
        if (percent != null) {
            val free = !share.locked && most > 0
            val ink = if (free) Ui.colors.accent else Ui.colors.soft
            Row(Modifier.padding(horizontal = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                IconAction(R.drawable.ic_minus, "Убавить долю «$name»", { onStep(percent - 1) }, tint = ink, enabled = free && percent > 0, size = 44.dp)
                Slider(
                    percent.toFloat(), { onMove(it.roundToInt()) },
                    Modifier.weight(1f).semantics {
                        contentDescription = "Доля «$name»"
                        if (free && most < 100) stateDescription = "$percent %, не больше $most %"
                    },
                    enabled = free, onValueChangeFinished = onDone, valueRange = 0f..100f,
                    thumb = {
                        if (share.locked) {
                            Box(Modifier.size(28.dp).clip(CircleShape).background(Ui.colors.accent), contentAlignment = Alignment.Center) {
                                Padlock(locked = true, Ui.colors.onAccent, Modifier.size(15.dp))
                            }
                        } else {
                            Box(Modifier.size(4.dp, 36.dp).clip(CircleShape).background(ink))
                        }
                    },
                    track = { if (share.locked) LockedTrack(percent) else ShareTrack(percent, most, burns, ink) },
                )
                IconAction(R.drawable.ic_plus, "Прибавить долю «$name»", { onStep(percent + 1) }, tint = ink, enabled = free && percent < most, size = 44.dp)
                LockButton(share.locked, if (share.locked) "Открыть замок «$name»" else "Закрепить долю «$name»", onLock, Modifier.padding(4.dp))
            }
        }
    }
}

/** Полоса закреплённой доли: тонкая и приглушённая, чтобы не путать с той, которую можно двигать. */
@Composable
private fun LockedTrack(percent: Int) {
    val done = Ui.colors.soft
    val rest = Ui.colors.line
    Canvas(Modifier.fillMaxWidth().height(14.dp)) {
        val thick = 3.dp.toPx()
        drawLine(rest, Offset(0f, center.y), Offset(size.width, center.y), thick, StrokeCap.Round)
        drawLine(done, Offset(0f, center.y), Offset(size.width * percent / 100, center.y), thick, StrokeCap.Round)
    }
}

/**
 * Полоса ползунка. Правее [most] она заштрихована: туда не пускают закреплённые доли других бюджетов.
 * Если [burns] процентов никому не достанутся, это место между ползунком и границей помечено красным.
 */
@Composable
private fun ShareTrack(percent: Int, most: Int, burns: Int, ink: Color) {
    val back = Ui.colors.inset
    val shut = Ui.colors.line
    val hatch = Ui.colors.soft
    val fire = Ui.colors.expense
    val card = Ui.colors.card
    Canvas(Modifier.fillMaxWidth().height(14.dp)) {
        fun x(value: Int) = size.width * value / 100
        val gap = 6.dp.toPx()
        val from = x(percent) + gap
        val outline = Path().apply { addRoundRect(RoundRect(size.toRect(), CornerRadius(size.height / 2))) }
        clipPath(outline) {
            clipRect(right = x(percent) - gap) { drawRect(ink) }
            clipRect(left = from) {
                drawRect(back)
                if (burns > 0) clipRect(left = from, right = x(most)) { hatched(fire.copy(alpha = 0.18f), fire) }
                clipRect(left = x(most)) { hatched(shut, hatch) }
            }
            // Граница видна, даже если ползунок дошёл до неё вплотную.
            if (most < 100) drawRect(hatch, Offset(x(most) - 1.dp.toPx(), 0f), Size(2.dp.toPx(), size.height))
        }
        val mark = 20.dp.toPx()
        if (burns > 0 && x(most) - from >= mark) alarm(Offset((from + x(most)) / 2, center.y), fire, card, mark / 2)
    }
}

private fun DrawScope.hatched(back: Color, line: Color) {
    drawRect(back)
    val step = 6.dp.toPx()
    var at = -size.height
    while (at < size.width) {
        drawLine(line, Offset(at, size.height), Offset(at + size.height, 0f), 1.5.dp.toPx())
        at += step
    }
}

/** Восклицательный знак в кружке. */
private fun DrawScope.alarm(at: Offset, back: Color, ink: Color, radius: Float = size.minDimension / 2) {
    drawCircle(back, radius, at)
    val thick = radius * 0.26f
    drawLine(ink, at.copy(y = at.y - radius * 0.5f), at.copy(y = at.y + radius * 0.12f), thick, StrokeCap.Round)
    drawCircle(ink, thick * 0.62f, at.copy(y = at.y + radius * 0.52f))
}

/** Выбор получателей остатка: одного или сразу нескольких. */
@Composable
fun ReceiversSheet(options: List<BudgetPlan>, chosen: List<Long>, onChoose: (List<Long>) -> Unit, onClose: () -> Unit) {
    val data = ledger
    var picked by remember { mutableStateOf(chosen.toSet()) }
    Sheet("Кому передавать остаток", onClose) {
        Text("Можно отметить несколько: остаток разделится поровну или по процентам.", style = Ui.small, color = Ui.colors.soft, modifier = Modifier.padding(start = 4.dp, bottom = 12.dp))
        Panel(Modifier.weight(1f, fill = false)) {
            Column(Modifier.verticalScroll(rememberScrollState())) {
                options.forEachIndexed { i, plan ->
                    val id = plan.budget.id
                    if (i > 0) Divider()
                    ChoiceRow(
                        plan.budget.name, data.limitText(plan), id in picked,
                        lead = { BudgetBadge(data.engine.categoriesOf(plan, plan.ruleAt(data.today), data.today), 40.dp) },
                    ) { picked = if (id in picked) picked - id else picked + id }
                }
            }
        }
        val ids = options.map { it.budget.id }.filter { it in picked }
        MainButton("Готово", { onChoose(ids); onClose() }, Modifier.padding(top = 12.dp), enabled = ids.isNotEmpty())
    }
}

/** Кому сейчас уходит остаток: «Отпуск» или «себе 20 %, Отпуск 50 %, Подарки 30 %». null: никому. */
fun Ledger.heirNames(budget: Budget, rule: BudgetRule): String? {
    val heirs = engine.heirs(budget, rule)
    if (heirs.none { it.budgetId != Share.SELF }) return null
    // Если кто-то выбыл, его долю делят остальные, и проценты из настроек уже неточны.
    val exact = heirs.size > 1 && heirs.size == rule.passTo.count { it.percent != 0 }
    return heirs.joinToString { share ->
        val name = if (share.budgetId == Share.SELF) "себе" else engine.plans.first { it.budget.id == share.budgetId }.budget.name
        name + if (exact && share.percent != null) " ${share.percent}$NBSP%" else ""
    }
}
