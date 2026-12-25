package app.exchequer.ui

import androidx.compose.ui.graphics.Color
import app.exchequer.data.ColorTheme

/*
 * Цвета тем. У каждой светлая и тёмная половина. Красный и зелёный для цифр у каждой половины свои: на зелёном
 * фоне сливается зелёный, на бордовом красный, и оба не должны путаться с цветом кнопок. Контраст и различимость
 * проверяет PaletteTest: новую тему достаточно дописать сюда и в [ColorTheme].
 */

private val LIGHT_LINES = listOf(0xFFEC4647, 0xFF00A37F, 0xFF257DE0, 0xFFF47230, 0xFF6A4CE2, 0xFFE0921A).map(::Color)
private val DARK_LINES = listOf(0xFFEB6263, 0xFF00A888, 0xFF338CED, 0xFFE76624, 0xFF9887EF, 0xFFD28E05).map(::Color)

private val MalachiteLight = Palette(
    dark = false,
    background = Color(0xFFE6ECE9), card = Color(0xFFF8FAF9), inset = Color(0xFFD8E1DC), line = Color(0xFFC5D1CB),
    text = Color(0xFF0F1C16), soft = Color(0xFF4C6157),
    accent = Color(0xFF1B4D37), onAccent = Color(0xFFF1F6F3), accentSoft = Color(0xFFC6D9CE),
    expense = Color(0xFFCB1D29), income = Color(0xFF0B7039), warning = Color(0xFF7E560A),
    edge = Color(0xFF10201A), repaid = Color(0xFF40335F), moved = Color(0xFF14330A), lines = LIGHT_LINES,
)

private val MalachiteDark = Palette(
    dark = true,
    background = Color(0xFF0A120E), card = Color(0xFF131D18), inset = Color(0xFF1C2A23), line = Color(0xFF2B3D34),
    text = Color(0xFFE2E9E6), soft = Color(0xFF9FB1A8),
    accent = Color(0xFFC3D0CB), onAccent = Color(0xFF0E1A14), accentSoft = Color(0xFF1F4A39),
    expense = Color(0xFFF87474), income = Color(0xFF67E58B), warning = Color(0xFFE3BE6A),
    edge = Color(0xFF040806), repaid = Color(0xFFCFC6F0), moved = Color(0xFFC9F5BA), lines = DARK_LINES,
)

private val GarnetLight = Palette(
    dark = false,
    background = Color(0xFFFAF1E9), card = Color(0xFFFFFDFB), inset = Color(0xFFF3E2D6), line = Color(0xFFE6CCBC),
    text = Color(0xFF2B110E), soft = Color(0xFF7A544A),
    accent = Color(0xFF7C1D1A), onAccent = Color(0xFFFFF5E6), accentSoft = Color(0xFFF2D6C6),
    expense = Color(0xFFD02B17), income = Color(0xFF0E7B4B), warning = Color(0xFF87590A),
    edge = Color(0xFF2B0F0C), repaid = Color(0xFF40335F), moved = Color(0xFF14330A), lines = LIGHT_LINES,
)

private val GarnetDark = Palette(
    dark = true,
    background = Color(0xFF170B0A), card = Color(0xFF241311), inset = Color(0xFF311C19), line = Color(0xFF4A2B26),
    text = Color(0xFFF6E9DA), soft = Color(0xFFC4A596),
    accent = Color(0xFFE2B04A), onAccent = Color(0xFF2A1606), accentSoft = Color(0xFF5C1F1B),
    expense = Color(0xFFEA6A5E), income = Color(0xFF7ADB86), warning = Color(0xFFE9C46A),
    edge = Color(0xFF080303), repaid = Color(0xFFCFC6F0), moved = Color(0xFFC9F5BA), lines = DARK_LINES,
)

private val LapisLight = Palette(
    dark = false,
    background = Color(0xFFEBF0F7), card = Color(0xFFFCFDFF), inset = Color(0xFFDCE5F0), line = Color(0xFFC6D3E4),
    text = Color(0xFF0F1B2D), soft = Color(0xFF50627A),
    accent = Color(0xFF1C3D69), onAccent = Color(0xFFF3F7FC), accentSoft = Color(0xFFCFDCEC),
    expense = Color(0xFFD41A1A), income = Color(0xFF0A784A), warning = Color(0xFF80560D),
    edge = Color(0xFF0E1828), repaid = Color(0xFF40335F), moved = Color(0xFF14330A), lines = LIGHT_LINES,
)

private val LapisDark = Palette(
    dark = true,
    background = Color(0xFF0A101A), card = Color(0xFF121B29), inset = Color(0xFF1B2738), line = Color(0xFF2A3A51),
    text = Color(0xFFE6ECF5), soft = Color(0xFF9FB0C7),
    accent = Color(0xFFD3A577), onAccent = Color(0xFF21140A), accentSoft = Color(0xFF1F3D66),
    expense = Color(0xFFF46A6F), income = Color(0xFF5FDC9E), warning = Color(0xFFE8B45C),
    edge = Color(0xFF03060B), repaid = Color(0xFFCFC6F0), moved = Color(0xFFC9F5BA), lines = DARK_LINES,
)

private val AmberLight = Palette(
    dark = false,
    background = Color(0xFFFBF6E6), card = Color(0xFFFFFEFA), inset = Color(0xFFF3E9C8), line = Color(0xFFE3D4A3),
    text = Color(0xFF221C0A), soft = Color(0xFF6A5E3C),
    accent = Color(0xFF5E4A08), onAccent = Color(0xFFFFF9E3), accentSoft = Color(0xFFF3DE97),
    expense = Color(0xFFCC2A0E), income = Color(0xFF376A10), warning = Color(0xFF805400),
    edge = Color(0xFF241C08), repaid = Color(0xFF40335F), moved = Color(0xFF14330A), lines = LIGHT_LINES,
)

private val AmberDark = Palette(
    dark = true,
    background = Color(0xFF110C02), card = Color(0xFF231904), inset = Color(0xFF352606), line = Color(0xFF6E500F),
    text = Color(0xFFFCF2DB), soft = Color(0xFFD0B27A),
    accent = Color(0xFFFFB000), onAccent = Color(0xFF221A02), accentSoft = Color(0xFF614506),
    expense = Color(0xFFF86941), income = Color(0xFF8AD95A), warning = Color(0xFFE8B45C),
    edge = Color(0xFF070603), repaid = Color(0xFFCFC6F0), moved = Color(0xFFC9F5BA), lines = DARK_LINES,
)

private val PorphyryLight = Palette(
    dark = false,
    background = Color(0xFFF6EEF4), card = Color(0xFFFFFCFE), inset = Color(0xFFECDDE8), line = Color(0xFFDCC7D6),
    text = Color(0xFF26101F), soft = Color(0xFF6E5267),
    accent = Color(0xFF702963), onAccent = Color(0xFFFFF5FC), accentSoft = Color(0xFFEACFE3),
    expense = Color(0xFFC4330F), income = Color(0xFF197751), warning = Color(0xFF855508),
    edge = Color(0xFF2A0F24), repaid = Color(0xFF40335F), moved = Color(0xFF14330A), lines = LIGHT_LINES,
)

private val PorphyryDark = Palette(
    dark = true,
    background = Color(0xFF140A13), card = Color(0xFF221320), inset = Color(0xFF301C2D), line = Color(0xFF482C43),
    text = Color(0xFFF4E9F1), soft = Color(0xFFC2A8BB),
    accent = Color(0xFFD9B65E), onAccent = Color(0xFF26180A), accentSoft = Color(0xFF5A2250),
    expense = Color(0xFFFF7A52), income = Color(0xFF77E296), warning = Color(0xFFE8B85F),
    edge = Color(0xFF080307), repaid = Color(0xFFCFC6F0), moved = Color(0xFFC9F5BA), lines = DARK_LINES,
)

private val SandstoneLight = Palette(
    dark = false,
    background = Color(0xFFFBF6EF), card = Color(0xFFFFFFFF), inset = Color(0xFFF4EBDE), line = Color(0xFFE8DCCC),
    text = Color(0xFF2E2119), soft = Color(0xFF76624F),
    accent = Color(0xFF7A5236), onAccent = Color(0xFFFFFFFF), accentSoft = Color(0xFFEFE2D2),
    expense = Color(0xFFD8290D), income = Color(0xFF017F48), warning = Color(0xFF8F5A0C),
    edge = Color(0xFF34241A), repaid = Color(0xFF40335F), moved = Color(0xFF14330A), lines = LIGHT_LINES,
)

private val SandstoneDark = Palette(
    dark = true,
    background = Color(0xFF1E1814), card = Color(0xFF2A221C), inset = Color(0xFF352B24), line = Color(0xFF43372E),
    text = Color(0xFFF0E5D7), soft = Color(0xFFB8A795),
    accent = Color(0xFFD9B48F), onAccent = Color(0xFF2E2119), accentSoft = Color(0xFF453628),
    expense = Color(0xFFFB755F), income = Color(0xFF82DE8F), warning = Color(0xFFE8B45C),
    edge = Color(0xFF080605), repaid = Color(0xFFCFC6F0), moved = Color(0xFFC9F5BA), lines = DARK_LINES,
)

fun palette(theme: ColorTheme, dark: Boolean): Palette = when (theme) {
    ColorTheme.MALACHITE -> if (dark) MalachiteDark else MalachiteLight
    ColorTheme.GARNET -> if (dark) GarnetDark else GarnetLight
    ColorTheme.LAPIS -> if (dark) LapisDark else LapisLight
    ColorTheme.AMBER -> if (dark) AmberDark else AmberLight
    ColorTheme.PORPHYRY -> if (dark) PorphyryDark else PorphyryLight
    ColorTheme.SANDSTONE -> if (dark) SandstoneDark else SandstoneLight
}
