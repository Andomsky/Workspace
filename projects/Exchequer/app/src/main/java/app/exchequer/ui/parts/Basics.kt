package app.exchequer.ui.parts

import androidx.annotation.DrawableRes
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.material3.Icon
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.ripple
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.boundsInParent
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.exchequer.R
import app.exchequer.ui.Ui

val CardShape = RoundedCornerShape(20.dp)
val FieldShape = RoundedCornerShape(16.dp)

/** Экран: закреплённая верхняя панель, содержимое и закреплённый низ. */
@Composable
fun Page(
    bar: @Composable () -> Unit,
    modifier: Modifier = Modifier,
    bottom: (@Composable () -> Unit)? = null,
    content: @Composable ColumnScope.() -> Unit,
) {
    Column(modifier.fillMaxSize().background(Ui.colors.background).imePadding()) {
        bar()
        Column(Modifier.weight(1f).fillMaxWidth().then(if (bottom == null) Modifier.navigationBarsPadding() else Modifier), content = content)
        bottom?.invoke()
    }
}

@Composable
fun AppBar(title: String, left: @Composable RowScope.() -> Unit = {}, right: @Composable RowScope.() -> Unit = {}) {
    Layout(
        contents = listOf(
            { Row(verticalAlignment = Alignment.CenterVertically, content = left) },
            { FitText(title, Ui.title) },
            { Row(verticalAlignment = Alignment.CenterVertically, content = right) },
        ),
        modifier = Modifier.fillMaxWidth().statusBarsPadding().height(56.dp).padding(horizontal = 4.dp),
    ) { (lefts, titles, rights), bounds ->
        // Заголовок по центру экрана, но если кнопкам тесно, он сдвигается и не залезает на них.
        val free = bounds.copy(minWidth = 0, minHeight = 0)
        val start = lefts.first().measure(free)
        val end = rights.first().measure(free)
        val text = titles.first().measure(free.copy(maxWidth = (bounds.maxWidth - start.width - end.width - 8.dp.roundToPx()).coerceAtLeast(0)))
        layout(bounds.maxWidth, bounds.maxHeight) {
            fun middle(height: Int) = (bounds.maxHeight - height) / 2
            val last = maxOf(start.width, bounds.maxWidth - end.width - text.width)
            start.place(0, middle(start.height))
            text.place(((bounds.maxWidth - text.width) / 2).coerceIn(start.width, last), middle(text.height))
            end.place(bounds.maxWidth - end.width, middle(end.height))
        }
    }
}

/** Одна строка, которая уменьшает шрифт, если не помещается: для сумм, заголовков и переключателей. */
@Composable
fun FitText(text: String, style: TextStyle, modifier: Modifier = Modifier, color: Color = Ui.colors.text, min: TextUnit = 10.sp) {
    BasicText(
        text, modifier, style = style.copy(color = color), maxLines = 1, softWrap = false,
        autoSize = TextAutoSize.StepBased(minFontSize = min, maxFontSize = style.fontSize, stepSize = 0.5.sp),
    )
}

/** Размер, который растёт вместе с крупным шрифтом телефона, чтобы подписи под значками не резались. */
@Composable
@ReadOnlyComposable
fun Dp.withFont(): Dp = this * LocalDensity.current.fontScale.coerceIn(1f, 1.4f)

@Composable
fun BackBar(title: String, onBack: () -> Unit, right: @Composable RowScope.() -> Unit = {}) =
    AppBar(title, left = { IconAction(R.drawable.ic_back, "Назад", onBack) }, right = right)

@Composable
fun IconAction(
    @DrawableRes icon: Int,
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    tint: Color = Ui.colors.text,
    enabled: Boolean = true,
    size: Dp = 48.dp,
) {
    Box(
        modifier.size(size).clip(CircleShape)
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick)
            .semantics { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) {
        Icon(painterResource(icon), null, Modifier.size(22.dp), tint = if (enabled) tint else Ui.colors.line)
    }
}

/** Значок с подписью: для кнопок, смысл которых по одной картинке не угадать. */
@Composable
fun CaptionAction(@DrawableRes icon: Int, caption: String, onClick: () -> Unit, modifier: Modifier = Modifier, tint: Color = Ui.colors.accent, enabled: Boolean = true) {
    val ink = if (enabled) tint else Ui.colors.soft.copy(alpha = 0.45f)
    Column(
        modifier.heightIn(min = 48.dp).widthIn(min = 64.dp).clip(FieldShape).clickable(enabled = enabled, role = Role.Button, onClick = onClick).padding(horizontal = 6.dp, vertical = 5.dp),
        horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center,
    ) {
        Icon(painterResource(icon), null, Modifier.size(22.dp), tint = ink)
        Text(caption, style = Ui.tiny, color = ink, maxLines = 1, modifier = Modifier.padding(top = 2.dp))
    }
}

@Composable
fun TextAction(text: String, onClick: () -> Unit, modifier: Modifier = Modifier, color: Color = Ui.colors.accent, enabled: Boolean = true) {
    Box(
        modifier.heightIn(min = 48.dp).clip(FieldShape).clickable(enabled = enabled, role = Role.Button, onClick = onClick)
            .padding(horizontal = 12.dp),
        contentAlignment = Alignment.Center,
    ) { Text(text, style = Ui.medium, color = if (enabled) color else Ui.colors.soft.copy(alpha = 0.5f)) }
}

/**
 * Карточка с тонкой линией вместо тени. [gesture] получает касания раньше нажатия:
 * так удержание поднимает карточку и не срабатывает заодно как нажатие.
 */
@Composable
fun Panel(
    modifier: Modifier = Modifier,
    padding: PaddingValues = PaddingValues(0.dp),
    gesture: Modifier = Modifier,
    onClick: (() -> Unit)? = null,
    content: @Composable ColumnScope.() -> Unit,
) {
    Column(
        modifier.fillMaxWidth().clip(CardShape).background(Ui.colors.card).border(1.dp, Ui.colors.line, CardShape)
            .then(if (onClick != null) Modifier.clickable(onClick = onClick) else Modifier).then(gesture).padding(padding),
        content = content,
    )
}

@Composable
fun Divider(start: Dp = 16.dp) {
    Box(Modifier.fillMaxWidth().padding(start = start).height(1.dp).background(Ui.colors.line))
}

@Composable
fun SectionTitle(text: String, modifier: Modifier = Modifier, trailing: String? = null) {
    Row(modifier.fillMaxWidth().padding(start = 4.dp, end = 4.dp, top = 20.dp, bottom = 8.dp), verticalAlignment = Alignment.Bottom) {
        Text(text, style = Ui.strong, color = Ui.colors.soft, modifier = Modifier.weight(1f))
        if (trailing != null) Text(trailing, style = Ui.small, color = Ui.colors.soft)
    }
}

/** Главная кнопка внизу экрана. */
@Composable
fun MainButton(text: String, onClick: () -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true) {
    Box(
        modifier.fillMaxWidth().height(54.dp).clip(FieldShape)
            .background(if (enabled) Ui.colors.accent else Ui.colors.inset)
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) { Text(text, style = Ui.strong, color = if (enabled) Ui.colors.onAccent else Ui.colors.soft) }
}

@Composable
fun BottomArea(content: @Composable ColumnScope.() -> Unit) {
    Column(
        Modifier.fillMaxWidth().background(Ui.colors.background).navigationBarsPadding().padding(horizontal = 16.dp, vertical = 12.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp), content = content,
    )
}

@Composable
fun SoftButton(text: String, onClick: () -> Unit, modifier: Modifier = Modifier, @DrawableRes icon: Int? = null) {
    Row(
        modifier.heightIn(min = 44.dp).clip(FieldShape).background(Ui.colors.accentSoft)
            .clickable(role = Role.Button, onClick = onClick).padding(horizontal = 14.dp, vertical = 10.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally), verticalAlignment = Alignment.CenterVertically,
    ) {
        if (icon != null) Icon(painterResource(icon), null, Modifier.size(18.dp), tint = Ui.colors.accent)
        Text(text, style = Ui.medium, color = Ui.colors.accent, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

/** Переключатель из двух–четырёх вариантов. Подсветка переезжает к выбранному. */
@Composable
fun <T> Segments(options: List<Pair<T, String>>, chosen: T, onChoose: (T) -> Unit, modifier: Modifier = Modifier, compact: Boolean = false) {
    val places = remember(options.size) { mutableStateListOf(*Array(options.size) { Rect.Zero }) }
    val target = places.getOrNull(options.indexOfFirst { it.first == chosen }) ?: Rect.Zero
    // Первое место занимаем сразу: ехать подсветке ещё неоткуда.
    var ready by remember { mutableStateOf(false) }
    val left by animateFloatAsState(target.left, if (ready) tween(260, easing = FastOutSlowInEasing) else snap(), label = "подсветка слева")
    val width by animateFloatAsState(target.width, if (ready) tween(260, easing = FastOutSlowInEasing) else snap(), label = "ширина подсветки")
    LaunchedEffect(target.width > 0) { if (target.width > 0) ready = true }
    val pill = Ui.colors.card
    Row(
        modifier.clip(FieldShape).background(Ui.colors.inset).padding(3.dp).drawBehind {
            if (width > 0) drawRoundRect(pill, Offset(left, target.top), Size(width, target.height), CornerRadius(13.dp.toPx()))
        },
    ) {
        options.forEachIndexed { i, (value, text) ->
            val on = value == chosen
            Box(
                Modifier.weight(1f, fill = !compact).heightIn(min = if (compact) 34.dp else 40.dp)
                    .onPlaced { places[i] = it.boundsInParent() }.clip(RoundedCornerShape(13.dp))
                    .clickable(role = Role.Tab) { onChoose(value) }.semantics { selected = on }
                    .padding(horizontal = if (compact) 9.dp else 6.dp),
                contentAlignment = Alignment.Center,
            ) { FitText(text, if (on) Ui.strong else Ui.medium, color = if (on) Ui.colors.text else Ui.colors.soft) }
        }
    }
}

/** Строка настройки или поля: подпись слева, значение справа. */
@Composable
fun FieldRow(
    title: String,
    modifier: Modifier = Modifier,
    value: String? = null,
    hint: String? = null,
    @DrawableRes icon: Int? = null,
    lead: (@Composable () -> Unit)? = null,
    valueColor: Color = Ui.colors.soft,
    chevron: Boolean = true,
    onClick: (() -> Unit)? = null,
) {
    Row(
        modifier.fillMaxWidth().then(if (onClick != null) Modifier.clickable(onClick = onClick) else Modifier)
            .heightIn(min = 60.dp).padding(horizontal = 16.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (lead != null) {
            lead()
            Spacer(Modifier.width(12.dp))
        } else if (icon != null) {
            Icon(painterResource(icon), null, Modifier.size(22.dp), tint = Ui.colors.accent)
            Spacer(Modifier.width(14.dp))
        }
        Column(Modifier.weight(1f)) {
            Text(title, style = Ui.medium, color = Ui.colors.text)
            if (hint != null) Text(hint, style = Ui.small, color = Ui.colors.soft)
        }
        if (value != null) {
            Spacer(Modifier.width(12.dp))
            Text(
                value, style = Ui.medium, color = valueColor, textAlign = TextAlign.End, maxLines = 2,
                overflow = TextOverflow.Ellipsis, modifier = Modifier.widthIn(max = 190.dp),
            )
        }
        if (chevron && onClick != null) {
            Spacer(Modifier.width(4.dp))
            Icon(painterResource(R.drawable.ic_right), null, Modifier.size(18.dp), tint = Ui.colors.soft)
        }
    }
}

@Composable
fun SwitchRow(
    title: String,
    checked: Boolean,
    onChange: (Boolean) -> Unit,
    modifier: Modifier = Modifier,
    hint: String? = null,
    enabled: Boolean = true,
    lead: (@Composable () -> Unit)? = null,
) {
    Row(
        modifier.fillMaxWidth().clickable(enabled = enabled, role = Role.Switch) { onChange(!checked) }
            .heightIn(min = 60.dp).padding(horizontal = 16.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (lead != null) Box(Modifier.padding(end = 14.dp)) { lead() }
        Column(Modifier.weight(1f).padding(end = 12.dp)) {
            Text(title, style = Ui.medium, color = Ui.colors.text)
            if (hint != null) Text(hint, style = Ui.small, color = Ui.colors.soft)
        }
        Toggle(checked, if (enabled) onChange else null)
    }
}

@Composable
fun Toggle(checked: Boolean, onChange: ((Boolean) -> Unit)?, modifier: Modifier = Modifier) = Switch(
    checked, onChange, modifier,
    colors = SwitchDefaults.colors(
        checkedThumbColor = Ui.colors.onAccent, checkedTrackColor = Ui.colors.accent,
        uncheckedThumbColor = Ui.colors.soft, uncheckedTrackColor = Ui.colors.inset, uncheckedBorderColor = Ui.colors.soft,
    ),
)

/** Поле ввода внутри карточки: подпись сверху, текст ниже. Нажимать можно в любом месте, не только на строке текста. */
@Composable
fun InputRow(
    title: String,
    value: String,
    onChange: (String) -> Unit,
    modifier: Modifier = Modifier,
    placeholder: String = "",
    singleLine: Boolean = true,
    maxLength: Int = 200,
    style: TextStyle = Ui.medium,
) {
    val field = remember { FocusRequester() }
    val keyboard = LocalSoftwareKeyboardController.current
    // Курсор стоит там, где его оставили. Если текст пришёл снаружи (открыли запись, выбрали подсказку), он в конце.
    var typed by remember { mutableStateOf(TextFieldValue(value, TextRange(value.length))) }
    // Теряя фокус, поле присылает свой прежний текст ещё раз. Без этой проверки он затёр бы только что выбранную подсказку.
    var sent by remember(value) { mutableStateOf(value) }
    Column(
        modifier.fillMaxWidth().pointerInput(keyboard) {
            detectTapGestures {
                field.requestFocus()
                keyboard?.show()
            }
        }.padding(horizontal = 16.dp, vertical = 10.dp),
    ) {
        Text(title, style = Ui.small, color = Ui.colors.soft)
        BasicTextField(
            if (typed.text == value) typed else TextFieldValue(value, TextRange(value.length)),
            {
                if (it.text.length <= maxLength) {
                    typed = it
                    if (it.text != sent) {
                        sent = it.text
                        onChange(it.text)
                    }
                }
            },
            Modifier.focusRequester(field).fillMaxWidth().padding(top = 2.dp).heightIn(min = 28.dp).semantics { contentDescription = title },
            singleLine = singleLine, textStyle = style.copy(color = Ui.colors.text), cursorBrush = SolidColor(Ui.colors.accent),
            keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Sentences),
            decorationBox = { field ->
                Box(contentAlignment = Alignment.CenterStart) {
                    if (value.isEmpty()) Text(placeholder, style = style, color = Ui.colors.soft.copy(alpha = 0.6f))
                    field()
                }
            },
        )
    }
}

@Composable
fun Empty(title: String, hint: String, modifier: Modifier = Modifier, action: (@Composable () -> Unit)? = null) {
    Column(modifier.fillMaxWidth().padding(horizontal = 32.dp, vertical = 28.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        Text(title, style = Ui.strong, color = Ui.colors.text, textAlign = TextAlign.Center)
        Text(hint, style = Ui.small, color = Ui.colors.soft, textAlign = TextAlign.Center, modifier = Modifier.padding(top = 4.dp))
        if (action != null) {
            Spacer(Modifier.height(14.dp))
            action()
        }
    }
}

/** Полоса использования лимита: чем ближе к нему, тем тревожнее цвет. */
@Composable
fun Progress(part: Float, modifier: Modifier = Modifier, height: Dp = 6.dp) {
    val color = usageColor(part)
    val appearance = rememberAppearance(part)
    Box(modifier.fillMaxWidth().height(height).appears(appearance).clip(CircleShape).background(color.copy(alpha = 0.18f))) {
        Box(Modifier.fillMaxWidth().grow(appearance, part).height(height).clip(CircleShape).background(color))
    }
}

@Composable
fun usageColor(part: Float): Color = when {
    part > 1f -> Ui.colors.expense
    part >= 0.85f -> Ui.colors.warning
    else -> Ui.colors.income
}

/** Нажатие без подсветки фона: для кругов и диаграмм. */
@Composable
fun Modifier.tap(label: String, onClick: () -> Unit): Modifier = clip(CircleShape).clickable(
    interactionSource = remember { MutableInteractionSource() }, indication = ripple(bounded = true), onClickLabel = label, onClick = onClick,
).semantics { role = Role.Button }
