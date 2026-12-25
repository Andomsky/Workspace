package app.exchequer.ui

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import app.exchequer.data.ColorTheme
import org.junit.Assert.assertTrue
import org.junit.Test

/** Любой текст в любой теме читается: контраст по WCAG. */
class PaletteTest {
    private fun contrast(a: Color, b: Color): Float {
        val (light, dark) = listOf(a.luminance(), b.luminance()).sortedDescending()
        return (light + 0.05f) / (dark + 0.05f)
    }

    @Test fun `контраст во всех темах`() {
        val weak = mutableListOf<String>()
        for (theme in ColorTheme.entries) for (dark in listOf(false, true)) {
            val p = palette(theme, dark)
            fun need(what: String, ink: Color, back: Color, least: Double) {
                val real = contrast(ink, back)
                if (real < least) weak += "$theme ${if (dark) "тёмная" else "светлая"}: $what $real, а нужно $least"
            }
            for ((name, back) in listOf("фон" to p.background, "карточка" to p.card, "углубление" to p.inset)) {
                need("текст, $name", p.text, back, 7.0)
                need("второстепенный текст, $name", p.soft, back, 4.5)
            }
            for ((name, back) in listOf("фон" to p.background, "карточка" to p.card)) {
                need("кнопки, $name", p.accent, back, 4.5)
                need("расход, $name", p.expense, back, 4.5)
                need("доход, $name", p.income, back, 4.5)
            }
            need("надпись на кнопке", p.onAccent, p.accent, 4.5)
            need("мягкая кнопка", p.accent, p.accentSoft, 4.5)
            need("предупреждение", p.warning, p.card, 4.5)
            need("погашение", p.repaid, p.card, 3.0)
            need("переводы", p.moved, p.card, 3.0)
        }
        assertTrue(weak.joinToString("\n"), weak.isEmpty())
    }
}
