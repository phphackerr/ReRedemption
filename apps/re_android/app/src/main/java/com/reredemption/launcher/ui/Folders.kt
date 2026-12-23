package com.reredemption.launcher.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.reredemption.launcher.Engine
import com.reredemption.launcher.Storage
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File

private class Line(val name: String, val folder: File, val isGame: Boolean)

/** The folders of the phone, to choose the game's from. */
@Composable
fun Folders(storage: Storage, back: () -> Unit, choose: (File) -> Unit) {
    val volumes = remember { storage.volumes() }
    // Nothing stands for the list of the phone's memory and the cards.
    var path by rememberSaveable { mutableStateOf(volumes.singleOrNull()?.root?.path) }
    fun up() {
        val isVolume = volumes.any { it.root.path == path }
        when {
            path == null || isVolume && volumes.size == 1 -> back()
            isVolume -> path = null
            else -> path = path?.let { File(it).parent }
        }
    }
    BackHandler { up() }

    val lines by produceState<List<Line>?>(null, path) {
        value = null
        value = withContext(Dispatchers.IO) {
            val folders = path?.let { Storage.folders(File(it)).map { folder -> folder.name to folder } }
                ?: volumes.map { it.name to it.root }
            folders.map { (name, folder) -> Line(name, folder, Engine.isGame(folder.path)) }
        }
    }

    Column(Modifier.fillMaxSize().background(Night.copy(alpha = .72f)).safeDrawingPadding()) {
        Header("Where is the game?", ::up)
        Text(
            path?.let(::short) ?: "This phone",
            Modifier.padding(horizontal = 24.dp).padding(bottom = 10.dp),
            style = Quiet,
            maxLines = 1,
            overflow = TextOverflow.StartEllipsis,
        )
        LazyColumn(
            Modifier.weight(1f),
            contentPadding = PaddingValues(horizontal = 16.dp, vertical = 4.dp),
            verticalArrangement = Arrangement.spacedBy(2.dp),
        ) {
            items(lines.orEmpty(), key = { it.folder.path }) { line ->
                FolderLine(line, isVolume = path == null) {
                    if (line.isGame) choose(line.folder) else path = line.folder.path
                }
            }
            if (lines?.isEmpty() == true) {
                item { Text("There are no folders in here.", Modifier.padding(12.dp), style = Quiet) }
            }
        }
        Text(
            if (storage.isOpen()) {
                "A folder with the game in it is marked with fangs. Tap it to choose it."
            } else {
                "The launcher may not see your files yet, so folders may be missing here."
            },
            Modifier.padding(horizontal = 24.dp, vertical = 12.dp),
            style = Quiet,
        )
    }
}

@Composable
private fun FolderLine(line: Line, isVolume: Boolean, onClick: () -> Unit) {
    val marked = if (line.isGame) Modifier.background(OldBlood).border(1.dp, FreshBlood, Cut) else Modifier
    Row(
        Modifier
            .fillMaxWidth()
            .clip(Cut)
            .then(marked)
            .clickable(onClick = onClick)
            .heightIn(min = 52.dp)
            .padding(horizontal = 14.dp),
        horizontalArrangement = Arrangement.spacedBy(14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        val icon = if (line.isGame) Icons.Fangs else if (isVolume) Icons.Card else Icons.Folder
        Icon(icon, null, Modifier.size(22.dp), if (line.isGame) Color.White else Dust)
        Text(line.name, Modifier.weight(1f), style = Plain, maxLines = 1, overflow = TextOverflow.Ellipsis)
        if (line.isGame) Text("The game", style = Quiet.copy(color = Bone))
    }
}

/** What the launcher and the game are made of, and on what terms. */
@Composable
fun Licences(back: () -> Unit) {
    val assets = LocalContext.current.assets
    val lines by produceState(emptyList<String>()) {
        value = withContext(Dispatchers.IO) {
            fun read(name: String) = assets.open("licences/$name").bufferedReader().use { it.readLines() }
            read("LICENSE") + listOf("", "—", "") + ANDROID + listOf("", "—", "") + read("THIRD_PARTY_LICENSES.txt")
        }
    }
    Column(Modifier.fillMaxSize().background(Night.copy(alpha = .72f)).safeDrawingPadding()) {
        Header("Licences", back)
        LazyColumn(contentPadding = PaddingValues(horizontal = 24.dp, vertical = 8.dp)) {
            items(lines) {
                Text(it, style = Quiet.copy(fontFamily = FontFamily.Monospace, fontSize = 10.sp, lineHeight = 14.sp))
            }
        }
    }
}

private val ANDROID = listOf(
    "The launcher is made with Jetpack Compose and other AndroidX libraries, Copyright The Android Open Source " +
        "Project, and the Kotlin libraries, Copyright JetBrains s.r.o. and Kotlin Programming Language contributors. " +
        "They are licensed under the Apache License 2.0, the text of which is below.",
)
