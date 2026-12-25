package app.exchequer.domain

import app.exchequer.data.BudgetRule
import app.exchequer.data.Share

/** Копеек в целом рубле, долларе и так далее. */
private const val WHOLE = 100L

private const val ALL = 100

private val Share.weight: Int get() = percent ?: 1

/** Сколько процентов остатка роздано. Меньше ста бывает, если недостающее некому отдать: оно сгорает. */
val List<Share>.given: Int get() = if (any { it.percent == null }) ALL else sumOf { it.weight }

/** Кому достанутся копейки: у кого доля больше, а при равных долях кто стоит выше. */
val List<Share>.main: Share? get() = maxByOrNull { it.weight }

/**
 * Делит между получателями [given] процентов остатка [sum]: каждому целые рубли, а копейки и всё, что осталось
 * от округления, получает [main]. Кому не досталось ничего, того в ответе нет.
 */
fun List<Share>.split(sum: Long, given: Int = this.given): Map<Long, Long> {
    val all = sumOf { it.weight }
    if (sum <= 0 || all == 0) return emptyMap()
    val gift = sum * given / ALL
    val parts = associateTo(LinkedHashMap()) { it.budgetId to gift * it.weight / all / WHOLE * WHOLE }
    main?.let { parts[it.budgetId] = parts.getValue(it.budgetId) + gift - parts.values.sum() }
    return parts.filterValues { it > 0 }
}

/**
 * Раскладывает [total] по весам целыми числами без потерь. Лишние единицы достаются тем, кого округление
 * обделило сильнее, а при равенстве верхним. Нулевые веса означают «поровну».
 */
fun apportion(total: Int, weights: List<Int>): List<Int> {
    if (weights.isEmpty()) return emptyList()
    val all = weights.sum()
    if (all == 0) return apportion(total, weights.map { 1 })
    val parts = weights.map { total * it / all }
    val favoured = weights.indices.sortedByDescending { total * weights[it] % all }.take(total - parts.sum()).toSet()
    return parts.mapIndexed { i, part -> if (i in favoured) part + 1 else part }
}

/** Проценты поровну: 34, 33, 33. С них начинается ручная настройка. */
fun List<Share>.evenly(): List<Share> = zip(apportion(ALL, map { 1 })) { share, percent -> Share(share.budgetId, percent) }

/** До скольких процентов можно поднять долю [id]: закреплённые доли своего не отдают. */
fun List<Share>.most(id: Long): Int = ALL - filter { it.budgetId != id && it.locked }.sumOf { it.weight }

/**
 * Двигает долю получателя [id] до [percent]. Остальные незакреплённые подвигаются в прежней пропорции, чтобы вместе
 * осталось ровно 100 %. Если закреплены все остальные, меняется только эта доля, а недостающее до ста сгорит.
 */
fun List<Share>.moved(id: Long, percent: Int): List<Share> {
    val most = most(id)
    val value = percent.coerceIn(0, most)
    val loose = filter { it.budgetId != id && !it.locked }
    val parts = loose.map { it.budgetId }.zip(apportion(most - value, loose.map { it.weight })).toMap() + (id to value)
    return map { share -> parts[share.budgetId]?.let { share.copy(percent = it) } ?: share }
}

/**
 * Новый набор получателей [ids], сверху вниз. Если проценты уже настроены, новичок получает среднюю долю от того,
 * что не закреплено, а прежние незакреплённые доли ужимаются или растут в той же пропорции.
 */
fun List<Share>.choosing(ids: List<Long>): List<Share> {
    val known = filter { it.budgetId in ids }.associateBy { it.budgetId }
    if (ids.size < 2 || known.isEmpty() || size < 2 || known.values.any { it.percent == null }) return ids.map { Share(it) }
    val movable = ids.filter { known[it]?.locked != true }
    if (movable.isEmpty()) return ids.map(known::getValue)
    val free = ALL - known.values.filter { it.locked }.sumOf { it.weight }
    val average = free / movable.size
    // Сначала средняя доля новичкам, остальное делят прежние. Если прежних нет, новички делят всё поровну.
    val old = movable.filter { it in known }
    val parts = if (old.isEmpty()) movable.zip(apportion(free, movable.map { 1 })).toMap()
    else old.zip(apportion(free - average * (movable.size - old.size), old.map { known.getValue(it).weight })).toMap()
    return ids.map { id -> known[id]?.takeIf { it.locked } ?: Share(id, parts[id] ?: average) }
}

/**
 * Назначает получателей остатка [ids]. Пока включён и перенос, бюджет сам участвует в дележе: его доля стоит первой.
 * Без [ids] только приводит нынешних получателей в согласие с тумблером переноса.
 */
fun BudgetRule.sharedWith(ids: List<Long> = passTo.map { it.budgetId }): BudgetRule {
    val others = ids - Share.SELF
    return copy(passTo = passTo.choosing(if (carryOver && others.isNotEmpty()) listOf(Share.SELF) + others else others))
}
