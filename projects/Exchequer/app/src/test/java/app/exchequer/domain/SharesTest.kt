package app.exchequer.domain

import app.exchequer.data.Converters
import app.exchequer.data.Share
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.random.Random

/** Делёж остатка между бюджетами и настройка долей ползунками. */
class SharesTest {
    private fun shares(vararg percents: Int?) = percents.mapIndexed { i, percent -> Share(i + 1L, percent) }
    private fun List<Share>.percents() = map { it.percent }

    @Test fun `поровну целыми рублями, копейки и лишний рубль верхнему`() {
        assertEquals(mapOf(1L to 334_50L, 2L to 333_00L, 3L to 333_00L), shares(null, null, null).split(1_000_50))
    }

    @Test fun `по процентам копейки получает тот, у кого доля больше`() {
        assertEquals(mapOf(1L to 200_00L, 2L to 500_77L, 3L to 300_00L), shares(20, 50, 30).split(1_000_77))
        assertEquals("при равных долях тот, кто выше", mapOf(1L to 200_00L, 2L to 400_77L, 3L to 400_00L), shares(20, 40, 40).split(1_000_77))
    }

    @Test fun `мелочь меньше рубля целиком у одного, пустой остаток ни у кого`() {
        assertEquals(mapOf(1L to 99L), shares(null, null).split(99))
        assertEquals(emptyMap<Long, Long>(), shares(null, null).split(0))
        assertEquals("ноль процентов не получает ничего", mapOf(2L to 500_05L), shares(0, 100).split(500_05))
        assertEquals(mapOf(1L to 123_45L), shares(null).split(123_45))
    }

    @Test fun `при любом дележе ничего не теряется, а копейки только у одного`() {
        val random = Random(7)
        repeat(20_000) {
            val count = random.nextInt(1, 8)
            var group = List(count) { i -> Share(i + 1L) }.evenly()
            repeat(3) { group = group.moved(random.nextLong(1, count + 1L), random.nextInt(0, 101)).map { it.copy(locked = random.nextBoolean()) } }
            val sum = random.nextLong(1, 5_000_000_00)
            val parts = group.split(sum)
            assertEquals("$group", if (group.given == 0) 0 else sum * group.given / 100, parts.values.sum())
            val main = group.maxBy { it.percent!! }.budgetId
            assertTrue("$group делит $sum: $parts", parts.all { (id, part) -> part > 0 && (part % 100 == 0L || id == main) })
        }
    }

    @Test fun `двигаешь одну долю, остальные подвигаются в прежней пропорции`() {
        assertEquals(listOf(34, 33, 33), shares(null, null, null).evenly().percents())
        assertEquals(listOf(50, 25, 25), shares(34, 33, 33).moved(1, 50).percents())
        assertEquals("80 делятся как 20 к 50", listOf(23, 57, 20), shares(20, 50, 30).moved(3, 20).percents())
        assertEquals("двоим хватает одного ползунка", listOf(30, 70), shares(50, 50).moved(2, 70).percents())
        assertEquals("из нулей поровну", listOf(40, 30, 30), shares(100, 0, 0).moved(1, 40).percents())
    }

    /** Закрывает замки на долях [ids]. */
    private fun List<Share>.lock(vararg ids: Long) = map { it.copy(locked = it.budgetId in ids) }

    @Test fun `закреплённая доля стоит и не пускает другие дальше своего`() {
        val group = shares(20, 40, 40).lock(1)
        assertEquals("первый на 20 под замком: второму доступно не больше 80", 80, group.most(2))
        assertEquals(listOf(20, 80, 0), group.moved(2, 100).percents())
        assertEquals(listOf(20, 30, 50), group.moved(2, 30).percents())
        assertEquals("без замков доступно всё", 100, shares(20, 40, 40).most(2))
        assertTrue("замок остаётся закрытым", group.moved(2, 30).first().locked)
    }

    @Test fun `50, 30 и 20 настраиваются в два движения`() {
        val first = shares(null, null, null).evenly().moved(1, 50)
        assertEquals(listOf(50, 30, 20), first.lock(1).moved(2, 30).percents())
    }

    @Test fun `если все остальные закреплены, недостающее до ста сгорает`() {
        val group = shares(20, 50, 30).lock(1, 2)
        val less = group.moved(3, 10)
        assertEquals("опускается только незакреплённый", listOf(20, 50, 10), less.percents())
        assertEquals(80, less.given)
        assertEquals("выше того, что оставили замки, не поднять", listOf(20, 50, 30), less.moved(3, 90).percents())
        assertEquals("из 1 000,50 каждому его проценты, 200 сгорают, копейки у большей доли", mapOf(1L to 200_00L, 2L to 500_40L, 3L to 100_00L), less.split(1_000_50))
        assertEquals("открыли замок: первое же движение возвращает ровно сто", 100, less.lock(1).moved(3, 25).given)
    }

    @Test fun `сумма всегда ровно сто, замки держат, а возвращённый ползунок возвращает всех`() {
        val random = Random(11)
        repeat(5_000) {
            val count = random.nextInt(2, 9)
            var group = List(count) { i -> Share(i + 1L) }.evenly()
            repeat(6) {
                val id = random.nextLong(1, count + 1L)
                group = group.lock(*(1L..count).filter { it != id && random.nextInt(3) == 0 }.toLongArray())
                val before = group
                if (before.given == 100) assertEquals(before, before.moved(id, before.first { it.budgetId == id }.percent!!))
                group = group.moved(id, random.nextInt(0, 101))
                val alone = group.count { !it.locked } == 1
                if (alone) assertTrue(group.given <= 100) else assertEquals(100, group.given)
                assertTrue(group.all { it.percent!! in 0..100 })
                assertEquals("под замком ничего не сдвинулось", before.filter { it.locked }, group.filter { it.locked })
            }
        }
    }

    @Test fun `новый получатель берёт среднюю долю, доля убранного уходит остальным`() {
        assertEquals(listOf(Share(1), Share(2)), emptyList<Share>().choosing(listOf(1, 2)))
        assertEquals("поровну остаётся поровну", listOf(Share(1), Share(2), Share(3)), shares(null, null).choosing(listOf(1, 2, 3)))
        assertEquals(listOf(40, 27, 33), shares(60, 40).choosing(listOf(1, 2, 3)).percents())
        assertEquals(listOf(Share(2, 63), Share(3, 37)), shares(20, 50, 30).choosing(listOf(2, 3)))
        assertEquals("одному проценты не нужны", listOf(Share(2)), shares(20, 50, 30).choosing(listOf(2)))
        val locked = shares(20, 50, 30).lock(1)
        assertEquals("закреплённые 20 не тронуты и с новичком", listOf(20, 34, 20, 26), locked.choosing(listOf(1, 2, 3, 4)).percents())
        assertEquals("и без одного из прежних", listOf(20, 80), locked.choosing(listOf(1, 2)).percents())
        assertEquals("закреплённые остаются при своём, доля убранного сгорит", shares(20, 50).lock(1, 2), shares(20, 50, 30).lock(1, 2).choosing(listOf(1, 2)))
        assertEquals("всё закреплено: новичок ждёт с нулём", listOf(20, 50, 30, 0), shares(20, 50, 30).lock(1, 2, 3).choosing(listOf(1, 2, 3, 4)).percents())
        assertEquals("порядок задаёт список бюджетов", listOf(Share(3, 30), Share(1, 20), Share(2, 50)), shares(20, 50, 30).choosing(listOf(3, 1, 2)))
    }

    @Test fun `доли записываются в базу и читаются обратно`() {
        val db = Converters()
        for (group in listOf(emptyList(), shares(null), shares(null, null), shares(20, 50, 30), shares(20, 50, 30).lock(1, 3))) assertEquals(group, db.toShares(db.fromShares(group)))
        assertEquals("1:20;2:80!", db.fromShares(shares(20, 80).lock(2)))
    }
}
