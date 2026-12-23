package com.reredemption.launcher.ui

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.State
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.reredemption.launcher.LauncherModel
import java.io.File

@Composable
fun Home(
    model: LauncherModel,
    isWide: Boolean,
    time: State<Float>,
    bite: () -> Float,
    askForAccess: () -> Unit,
    start: () -> Unit,
    open: (Screen) -> Unit,
) {
    val all = Modifier.fillMaxSize().safeDrawingPadding()
    if (isWide) {
        Row(all.padding(horizontal = 28.dp, vertical = 18.dp), verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.weight(1f).fillMaxHeight(), contentAlignment = Alignment.Center) {
                Emblem(time, bite, Modifier.fillMaxHeight(.94f))
            }
            Column(
                Modifier.weight(1.1f).widthIn(max = 520.dp).verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(14.dp),
            ) {
                Name(Modifier.fillMaxWidth().padding(bottom = 6.dp))
                Actions(model, time, askForAccess, start, open)
            }
        }
    } else {
        Column(
            all.padding(horizontal = 24.dp).padding(top = 12.dp, bottom = 16.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Box(Modifier.weight(1f).fillMaxWidth(), contentAlignment = Alignment.Center) {
                Emblem(time, bite, Modifier.fillMaxHeight(.82f).widthIn(max = 420.dp))
            }
            Name(Modifier.padding(bottom = 26.dp))
            Column(Modifier.widthIn(max = 480.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
                Actions(model, time, askForAccess, start, open)
            }
        }
    }
}

@Composable
private fun Name(modifier: Modifier) = Column(modifier, horizontalAlignment = Alignment.CenterHorizontally) {
    Text("REREDEMPTION", style = Carved.copy(fontSize = 27.sp, letterSpacing = 5.sp), maxLines = 1)
    Text(
        "An open engine for Vampire: The Masquerade – Redemption",
        style = Quiet.copy(textAlign = TextAlign.Center),
    )
}

private enum class Stage { Unknown, NoAccess, Searching, Several, Missing, Ready }

private fun stage(model: LauncherModel): Stage = when {
    !model.isKnown -> Stage.Unknown
    model.game != null -> Stage.Ready
    model.found.isNotEmpty() -> Stage.Several
    !model.hasAccess -> Stage.NoAccess
    model.searching != null -> Stage.Searching
    else -> Stage.Missing
}

@Composable
private fun Actions(
    model: LauncherModel,
    time: State<Float>,
    askForAccess: () -> Unit,
    start: () -> Unit,
    open: (Screen) -> Unit,
) = AnimatedContent(stage(model), transitionSpec = { fadeIn() togetherWith fadeOut() }, label = "stage") { stage ->
    Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
        when (stage) {
            Stage.Unknown -> {}
            Stage.NoAccess -> {
                Plate {
                    Text("Where is your game?", style = Heading)
                    Text(
                        "Copy the folder of the PC game to this phone, anywhere you like, and let the launcher " +
                            "see your files. It finds the game by itself.",
                        style = Plain.copy(color = Dust),
                    )
                }
                BloodButton("ALLOW", time, askForAccess, Modifier.fillMaxWidth())
            }
            Stage.Searching -> Plate {
                Text("Looking for the game…", style = Heading)
                Text(short(model.searching.orEmpty()), style = Quiet, maxLines = 1, overflow = TextOverflow.StartEllipsis)
                StoneButton("Choose the folder myself", { open(Screen.Folders) }, Modifier.fillMaxWidth(), Icons.Folder)
            }
            Stage.Several -> Plate {
                Text("Which one shall it be?", style = Heading)
                for (folder in model.found.take(5)) {
                    StoneButton(short(folder), { model.choose(File(folder)) }, Modifier.fillMaxWidth(), Icons.Fangs)
                }
            }
            Stage.Missing -> {
                Plate {
                    Text("The game is not here yet", style = Heading)
                    Text(
                        "Copy its whole folder from the PC, the one with Chronicles and Resource.nob, for example " +
                            "to Games/Redemption.",
                        style = Plain.copy(color = Dust),
                    )
                }
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    StoneButton("Search again", model::search, Modifier.weight(1f))
                    StoneButton("Choose", { open(Screen.Folders) }, Modifier.weight(1f), Icons.Folder)
                }
            }
            Stage.Ready -> {
                BloodButton("PLAY", time, start, Modifier.fillMaxWidth())
                StoneButton("Settings", { open(Screen.Settings) }, Modifier.fillMaxWidth(), Icons.Settings)
                Row(
                    Modifier.fillMaxWidth().clickable { open(Screen.Folders) }.heightIn(min = 48.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Icon(Icons.Folder, "The game's folder", Modifier.size(16.dp), Dust)
                    Text(short(model.game.orEmpty()), style = Quiet, maxLines = 1, overflow = TextOverflow.StartEllipsis)
                }
            }
        }
    }
}

/** A folder as the player knows it. */
fun short(path: String): String = path.removePrefix("/storage/emulated/0").trim('/').ifEmpty { "Phone memory" }
