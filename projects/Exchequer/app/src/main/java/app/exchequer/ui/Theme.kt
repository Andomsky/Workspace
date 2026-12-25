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
import app.exchequer.data.ColorTheme
import app.exchequer.data.ThemeMode

/** Цвета одной половины темы: светлой или тёмной. Сами темы в Palettes.kt. */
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
    /** Переводы в карточке счёта. */
    val moved: Color,
    /** Линии графика счетов: расходы, доходы, кредиты, кредитки, погашения, проценты. */
    val lines: List<Color>,
)

private val LocalPalette = staticCompositionLocalOf { palette(ColorTheme.MALACHITE, dark = false) }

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

/** Светло или темно: по настройке, а если она «как на телефоне», то по телефону. */
@Composable
fun isDark(mode: ThemeMode): Boolean = when (mode) {
    ThemeMode.SYSTEM -> isSystemInDarkTheme()
    ThemeMode.LIGHT -> false
    ThemeMode.DARK -> true
}

/** Рисует [content] в чужой теме: для образцов на экране выбора. */
@Composable
fun WithPalette(palette: Palette, content: @Composable () -> Unit) = CompositionLocalProvider(LocalPalette provides palette, content = content)

@Composable
fun ExchequerTheme(theme: ColorTheme, mode: ThemeMode, content: @Composable () -> Unit) {
    val dark = isDark(mode)
    val p = palette(theme, dark)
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
