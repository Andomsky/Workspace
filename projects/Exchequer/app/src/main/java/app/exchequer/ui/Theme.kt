package app.exchequer.ui

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp
import app.exchequer.R
import app.exchequer.data.ThemeMode

/** Тёплая палитра в тон иконкам: сливочный фон и кофейные тексты, в тёмной теме наоборот. */
@Immutable
data class Palette(
    val dark: Boolean,
    val background: Color,
    val card: Color,
    val inset: Color,
    val line: Color,
    val text: Color,
    val soft: Color,
    val accent: Color,
    val onAccent: Color,
    val accentSoft: Color,
    val expense: Color,
    val income: Color,
    val warning: Color,
    /** Тёмная окантовка колец и иконок в стиле «Кольцо», одна и та же по смыслу в обеих темах. */
    val edge: Color,
    /** Погашение долгов на «Финансах»: темнее (в тёмной теме светлее) любой стандартной категории, чтобы не спутать. */
    val repaid: Color,
    /** Линии графика счетов: расходы, доходы, кредиты, кредитки, погашения, проценты. */
    val lines: List<Color>,
)

private val Light = Palette(
    dark = false,
    background = Color(0xFFFBF6EF), card = Color(0xFFFFFFFF), inset = Color(0xFFF4EBDE), line = Color(0xFFE8DCCC),
    text = Color(0xFF2E2119), soft = Color(0xFF76624F),
    accent = Color(0xFF7A5236), onAccent = Color(0xFFFFFFFF), accentSoft = Color(0xFFEFE2D2),
    expense = Color(0xFFB23F2E), income = Color(0xFF2A7048), warning = Color(0xFF8F5A0C),
    edge = Color(0xFF34241A), repaid = Color(0xFF40335F),
    lines = listOf(0xFFEC4647, 0xFF00A37F, 0xFF257DE0, 0xFFF47230, 0xFF6A4CE2, 0xFFE0921A).map(::Color),
)

private val Dark = Palette(
    dark = true,
    background = Color(0xFF1E1814), card = Color(0xFF2A221C), inset = Color(0xFF352B24), line = Color(0xFF43372E),
    text = Color(0xFFF0E5D7), soft = Color(0xFFB8A795),
    accent = Color(0xFFD9B48F), onAccent = Color(0xFF2E2119), accentSoft = Color(0xFF453628),
    expense = Color(0xFFF0907C), income = Color(0xFF7CCB98), warning = Color(0xFFE8B45C),
    edge = Color(0xFF080605), repaid = Color(0xFFCFC6F0),
    lines = listOf(0xFFEB6263, 0xFF00A888, 0xFF338CED, 0xFFE76624, 0xFF9887EF, 0xFFD28E05).map(::Color),
)

private val LocalPalette = staticCompositionLocalOf { Light }

val Inter = FontFamily(
    Font(R.font.inter_regular, FontWeight.Normal),
    Font(R.font.inter_medium, FontWeight.Medium),
    Font(R.font.inter_semibold, FontWeight.SemiBold),
    Font(R.font.inter_bold, FontWeight.Bold),
)

object Ui {
    val colors: Palette @Composable @ReadOnlyComposable get() = LocalPalette.current

    private val base = TextStyle(fontFamily = Inter)
    val hero = base.copy(fontSize = 32.sp, lineHeight = 38.sp, fontWeight = FontWeight.SemiBold, letterSpacing = (-0.6).sp)
    val figure = base.copy(fontSize = 22.sp, lineHeight = 28.sp, fontWeight = FontWeight.SemiBold, letterSpacing = (-0.3).sp)
    val title = base.copy(fontSize = 18.sp, lineHeight = 24.sp, fontWeight = FontWeight.SemiBold)
    val strong = base.copy(fontSize = 15.sp, lineHeight = 20.sp, fontWeight = FontWeight.SemiBold)
    val medium = base.copy(fontSize = 15.sp, lineHeight = 20.sp, fontWeight = FontWeight.Medium)
    val body = base.copy(fontSize = 15.sp, lineHeight = 21.sp)
    val small = base.copy(fontSize = 13.sp, lineHeight = 18.sp)
    val tiny = base.copy(fontSize = 11.sp, lineHeight = 14.sp)

    /** Цифры одинаковой ширины: только для колонок, которые должны стоять ровно. */
    fun tabular(style: TextStyle) = style.copy(fontFeatureSettings = "tnum")
}

private val MaterialType = Typography().run {
    fun TextStyle.inter() = copy(fontFamily = Inter)
    copy(
        displayLarge = displayLarge.inter(), displayMedium = displayMedium.inter(), displaySmall = displaySmall.inter(),
        headlineLarge = headlineLarge.inter(), headlineMedium = headlineMedium.inter(), headlineSmall = headlineSmall.inter(),
        titleLarge = titleLarge.inter(), titleMedium = titleMedium.inter(), titleSmall = titleSmall.inter(),
        bodyLarge = Ui.body, bodyMedium = Ui.body, bodySmall = Ui.small,
        labelLarge = labelLarge.inter(), labelMedium = labelMedium.inter(), labelSmall = labelSmall.inter(),
    )
}

@Composable
fun ExchequerTheme(mode: ThemeMode, content: @Composable () -> Unit) {
    val dark = when (mode) {
        ThemeMode.SYSTEM -> isSystemInDarkTheme()
        ThemeMode.LIGHT -> false
        ThemeMode.DARK -> true
    }
    val p = if (dark) Dark else Light
    val scheme = if (dark) darkColorScheme() else lightColorScheme()
    CompositionLocalProvider(LocalPalette provides p) {
        MaterialTheme(
            colorScheme = scheme.copy(
                primary = p.accent, onPrimary = p.onAccent, primaryContainer = p.accentSoft, onPrimaryContainer = p.text,
                secondary = p.accent, onSecondary = p.onAccent, secondaryContainer = p.accentSoft, onSecondaryContainer = p.text,
                background = p.background, onBackground = p.text, surface = p.background, onSurface = p.text,
                surfaceVariant = p.inset, onSurfaceVariant = p.soft, surfaceTint = p.card,
                surfaceContainerLowest = p.card, surfaceContainerLow = p.card, surfaceContainer = p.card,
                surfaceContainerHigh = p.card, surfaceContainerHighest = p.inset,
                outline = p.soft, outlineVariant = p.line, error = p.expense, onError = p.onAccent,
            ),
            typography = MaterialType,
            content = content,
        )
    }
}
