package com.reredemption.launcher.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import com.reredemption.launcher.BuildConfig
import com.reredemption.launcher.LauncherModel
import com.reredemption.launcher.Setting
import com.reredemption.launcher.Words
import com.reredemption.launcher.say
import kotlinx.coroutines.launch

@Composable
fun Settings(model: LauncherModel, isWide: Boolean, back: () -> Unit, open: (Screen) -> Unit, shareLog: () -> Unit) {
    val pages = model.settings.groupBy { it.page }
    // The launcher's own settings come after those of the game.
    val own = say("page.launcher")
    val titles = pages.keys + own
    val pager = rememberPagerState { titles.size }
    val scope = rememberCoroutineScope()

    @Composable
    fun tabs() = titles.forEachIndexed { place, title ->
        Tab(title, pager.currentPage == place, isWide) { scope.launch { pager.animateScrollToPage(place) } }
    }

    @Composable
    fun page(place: Int) = Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 24.dp, vertical = 8.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Column(Modifier.widthIn(max = 640.dp)) {
            val title = titles.elementAt(place)
            if (title == own) Own(model, open, shareLog)
            pages[title].orEmpty().forEachIndexed { number, setting ->
                if (number > 0) HorizontalDivider(color = Edge.copy(alpha = .5f))
                SettingRow(setting, model::preview, model::change)
            }
        }
    }

    val all = Modifier.fillMaxSize().background(Night.copy(alpha = .72f)).safeDrawingPadding()
    if (isWide) {
        Row(all) {
            Column(Modifier.width(210.dp).fillMaxHeight()) {
                Header(say("home.settings"), back)
                Column(Modifier.verticalScroll(rememberScrollState())) { tabs() }
            }
            HorizontalPager(pager, Modifier.weight(1f)) { page(it) }
        }
    } else {
        Column(all) {
            Header(say("home.settings"), back)
            Row(Modifier.horizontalScroll(rememberScrollState()).padding(horizontal = 12.dp)) { tabs() }
            HorizontalDivider(color = Edge)
            HorizontalPager(pager, Modifier.weight(1f)) { page(it) }
        }
    }
}

@Composable
fun Header(title: String, back: () -> Unit) = Row(
    Modifier.padding(horizontal = 8.dp, vertical = 6.dp),
    verticalAlignment = Alignment.CenterVertically,
) {
    IconButton(Icons.Back, say("phone.back"), back)
    Text(title, style = Heading, maxLines = 1)
}

@Composable
private fun Tab(title: String, isOpen: Boolean, isWide: Boolean, onClick: () -> Unit) {
    val place = remember { BringIntoViewRequester() }
    LaunchedEffect(isOpen) { if (isOpen) place.bringIntoView() }
    val mark = if (isOpen) FreshBlood else Color.Transparent
    val modifier = Modifier
        .bringIntoViewRequester(place)
        .selectable(isOpen, role = Role.Tab, onClick = onClick)
    val style = Plain.copy(color = if (isOpen) Bone else Dust)
    if (isWide) {
        Row(modifier.fillMaxWidth().height(48.dp), verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.width(3.dp).height(26.dp).background(mark))
            Text(title, Modifier.padding(start = 20.dp), style = style)
        }
    } else {
        Column(modifier.height(48.dp).width(androidx.compose.foundation.layout.IntrinsicSize.Max)) {
            Box(Modifier.weight(1f).padding(horizontal = 12.dp), contentAlignment = Alignment.Center) {
                Text(title, style = style, maxLines = 1)
            }
            Box(Modifier.fillMaxWidth().padding(horizontal = 12.dp).height(3.dp).background(mark))
        }
    }
}

@Composable
private fun Own(model: LauncherModel, open: (Screen) -> Unit, shareLog: () -> Unit) {
    LanguageRow(model)
    HorizontalDivider(color = Edge.copy(alpha = .5f))
    ToggleRow(
        say("own.atOnce"),
        say("own.atOnce.note"),
        model.startsAtOnce,
        onChange = model::startAtOnce,
    )
    HorizontalDivider(color = Edge.copy(alpha = .5f))
    Way(say("own.folder"), model.game?.let(::short) ?: say("phone.folders.none")) { open(Screen.Folders) }
    HorizontalDivider(color = Edge.copy(alpha = .5f))
    Way(say("phone.log"), say("phone.log.note"), shareLog)
    HorizontalDivider(color = Edge.copy(alpha = .5f))
    Way(say("own.licences"), say("phone.version", "version" to BuildConfig.VERSION_NAME)) { open(Screen.Licences) }
}

/** First comes the language of the phone, then all that the launcher knows. */
@Composable
private fun LanguageRow(model: LauncherModel) {
    val codes = listOf("") + Words.languages.map { it.code }
    val names = listOf(say("own.language.automatic")) + Words.languages.map { it.name }
    val place = codes.indexOf(model.language).coerceAtLeast(0).toFloat()
    val setting = Setting("", "language", say("own.language"), "", place, false, Setting.Kind.Choice(names))
    SettingRow(setting, { _, _ -> null }) { _, chosen -> model.speak(codes[chosen.toInt()]) }
}

/** A line that leads somewhere. */
@Composable
private fun Way(label: String, note: String, onClick: () -> Unit) = Row(
    Modifier.fillMaxWidth().clickable(onClick = onClick).heightIn(min = 60.dp).padding(vertical = 10.dp),
    horizontalArrangement = Arrangement.spacedBy(12.dp),
    verticalAlignment = Alignment.CenterVertically,
) {
    Column(Modifier.weight(1f)) {
        Text(label, style = Plain)
        Text(note, style = Quiet)
    }
    Icon(Icons.Forward, null, tint = Dust)
}
