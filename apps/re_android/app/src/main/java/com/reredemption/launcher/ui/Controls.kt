package com.reredemption.launcher.ui

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.Slider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.draw.scale
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.reredemption.launcher.Setting
import kotlin.math.roundToInt

/** A dark plate that things are written on. */
@Composable
fun Plate(modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) = Column(
    modifier.fillMaxWidth().clip(Cut).background(Coal).border(1.dp, Edge, Cut).padding(18.dp),
    verticalArrangement = Arrangement.spacedBy(10.dp),
    content = content,
)

@Composable
private fun Pressed(
    onClick: () -> Unit,
    enabled: Boolean,
    fill: Brush,
    border: BorderStroke,
    modifier: Modifier,
    content: @Composable BoxScope.() -> Unit,
) {
    val touches = remember { MutableInteractionSource() }
    val isPressed by touches.collectIsPressedAsState()
    val scale by animateFloatAsState(if (isPressed) .97f else 1f, label = "press")
    Box(
        modifier
            .scale(scale)
            .alpha(if (enabled) 1f else .4f)
            .clip(Cut)
            .background(fill)
            .border(border, Cut)
            .clickable(touches, indication = null, enabled = enabled, role = Role.Button, onClick = onClick)
            .drawWithContent {
                drawContent()
                if (isPressed) drawRect(Color.Black.copy(alpha = .2f))
            },
        contentAlignment = Alignment.Center,
        content = content,
    )
}

/** The button everything here is for. A gleam runs over it now and then. */
@Composable
fun BloodButton(text: String, time: State<Float>, onClick: () -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true) =
    Pressed(
        onClick,
        enabled,
        Brush.verticalGradient(listOf(Color(0xFFC81C28), Blood, Color(0xFF6E0B13))),
        BorderStroke(1.dp, Brush.verticalGradient(listOf(Color(0xFFF07A80), Color(0xFF7D1820)))),
        modifier.height(62.dp).drawWithContent { drawContent(); if (enabled) gleam(time.value) },
    ) {
        Text(text, style = Carved.copy(fontSize = 22.sp, letterSpacing = 8.sp, color = Color.White))
    }

private fun DrawScope.gleam(now: Float) {
    val place = (now % 5f) / .9f
    if (place > 1f) return
    val width = size.height * 1.2f
    val x = -width + (size.width + 2 * width) * place
    val inset = 12.dp.toPx()
    val brush = Brush.horizontalGradient(
        listOf(Color.Transparent, Color.White.copy(alpha = .2f), Color.Transparent), x, x + width,
    )
    val from = x.coerceIn(inset, size.width - inset)
    val to = (x + width).coerceIn(inset, size.width - inset)
    if (to > from) drawRect(brush, Offset(from, 1f), Size(to - from, size.height - 2f))
}

@Composable
fun StoneButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    icon: ImageVector? = null,
    enabled: Boolean = true,
) = Pressed(onClick, enabled, Brush.verticalGradient(listOf(Color(0xFF241B19), Coal)), BorderStroke(1.dp, Edge), modifier.heightIn(min = 50.dp)) {
    Row(
        Modifier.padding(horizontal = 14.dp, vertical = 10.dp),
        horizontalArrangement = Arrangement.spacedBy(10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (icon != null) Icon(icon, null, Modifier.size(20.dp), Dust)
        Text(text, style = Plain, maxLines = 1)
    }
}

@Composable
fun IconButton(icon: ImageVector, name: String, onClick: () -> Unit, modifier: Modifier = Modifier) = Box(
    modifier.size(48.dp).clip(Cut).clickable(role = Role.Button, onClick = onClick).semantics { contentDescription = name },
    contentAlignment = Alignment.Center,
) { Icon(icon, null, Modifier.size(24.dp), Bone) }

/** A setting with what it is chosen with. */
@Composable
fun SettingRow(setting: Setting, preview: suspend (Setting, Float) -> String?, change: (Setting, Float) -> Unit) {
    val modifier = Modifier.alpha(if (setting.idle) .4f else 1f)
    when (val kind = setting.kind) {
        Setting.Kind.Toggle -> ToggleRow(setting.label, setting.note, setting.value != 0f, modifier, !setting.idle) {
            change(setting, if (it) 1f else 0f)
        }
        is Setting.Kind.Slider -> SliderRow(setting, kind, modifier, preview) { change(setting, it) }
        is Setting.Kind.Choice -> ChoiceRow(setting, kind.options, modifier) { change(setting, it.toFloat()) }
    }
}

@Composable
private fun Label(label: String, note: String, modifier: Modifier = Modifier) = Column(modifier) {
    Text(label, style = Plain)
    if (note.isNotEmpty()) Text(note, style = Quiet)
}

@Composable
fun ToggleRow(
    label: String,
    note: String,
    isOn: Boolean,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    onChange: (Boolean) -> Unit,
) = Row(
    modifier
        .fillMaxWidth()
        .toggleable(isOn, enabled = enabled, role = Role.Switch, onValueChange = onChange)
        .heightIn(min = 56.dp)
        .padding(vertical = 10.dp),
    horizontalArrangement = Arrangement.spacedBy(16.dp),
    verticalAlignment = Alignment.CenterVertically,
) {
    Label(label, note, Modifier.weight(1f))
    val place by animateFloatAsState(if (isOn) 1f else 0f, label = "switch")
    val fill by animateColorAsState(if (isOn) OldBlood else Color(0xFF1B1514), label = "switch")
    val edge by animateColorAsState(if (isOn) Blood else Edge, label = "switch")
    Box(Modifier.size(50.dp, 26.dp).clip(SmallCut).background(fill).border(1.dp, edge, SmallCut)) {
        Canvas(Modifier.matchParentSize()) {
            val x = size.height / 2 + (size.width - size.height) * place
            diamond(Offset(x, size.height / 2), 5.5.dp.toPx(), if (isOn) Bone else Dust)
        }
    }
}

private fun DrawScope.diamond(at: Offset, half: Float, color: Color) =
    rotate(45f, at) { drawRect(color, at - Offset(half, half), Size(half * 2, half * 2)) }

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun SliderRow(
    setting: Setting,
    kind: Setting.Kind.Slider,
    modifier: Modifier,
    preview: suspend (Setting, Float) -> String?,
    onChange: (Float) -> Unit,
) = Column(modifier.fillMaxWidth().padding(vertical = 10.dp)) {
    var value by remember(setting.value) { mutableFloatStateOf(setting.value) }
    var shown by remember(kind.shown) { mutableStateOf(kind.shown) }
    LaunchedEffect(value) {
        shown = if (value == setting.value) kind.shown else preview(setting, value) ?: shown
    }
    Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
        Label(setting.label, setting.note, Modifier.weight(1f))
        Text(shown, style = Plain.copy(color = FreshBlood))
    }
    Slider(
        value = value,
        onValueChange = { value = it },
        onValueChangeFinished = { if (value != setting.value) onChange(value) },
        valueRange = kind.from..kind.to,
        steps = ((kind.to - kind.from) / kind.step).roundToInt() - 1,
        enabled = !setting.idle,
        modifier = Modifier.semantics { contentDescription = setting.label },
        thumb = {
            Canvas(Modifier.size(22.dp)) {
                diamond(center, 8.dp.toPx(), Night)
                diamond(center, 6.dp.toPx(), Bone)
            }
        },
        track = { state ->
            val part = (state.value - kind.from) / (kind.to - kind.from)
            Canvas(Modifier.fillMaxWidth().height(22.dp)) {
                val height = 4.dp.toPx()
                val top = (size.height - height) / 2
                drawRect(Edge, Offset(0f, top), Size(size.width, height))
                drawRect(
                    Brush.horizontalGradient(listOf(OldBlood, FreshBlood), 0f, size.width),
                    Offset(0f, top),
                    Size(size.width * part, height),
                )
            }
        },
    )
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ChoiceRow(setting: Setting, options: List<String>, modifier: Modifier, onChange: (Int) -> Unit) = Column(
    modifier.fillMaxWidth().padding(vertical = 12.dp),
    verticalArrangement = Arrangement.spacedBy(10.dp),
) {
    Label(setting.label, setting.note)
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        options.forEachIndexed { place, option ->
            val isChosen = place == setting.value.toInt()
            val fill by animateColorAsState(if (isChosen) OldBlood else Color(0xFF1B1514), label = "choice")
            val edge by animateColorAsState(if (isChosen) FreshBlood else Edge, label = "choice")
            Box(
                Modifier
                    .heightIn(min = 42.dp)
                    .clip(SmallCut)
                    .background(fill)
                    .border(1.dp, edge, SmallCut)
                    .selectable(isChosen, enabled = !setting.idle, role = Role.RadioButton) { if (!isChosen) onChange(place) }
                    .padding(horizontal = 16.dp),
                contentAlignment = Alignment.Center,
            ) { Text(option, style = Plain.copy(fontSize = 14.sp, color = if (isChosen) Bone else Dust)) }
        }
    }
}
