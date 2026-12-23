package com.reredemption.launcher.ui

import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutLinearInEasing
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import com.reredemption.launcher.LauncherModel
import com.reredemption.launcher.say
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** What takes up the launcher's window. Those further on come in from the right. */
enum class Screen { Home, Settings, Folders, Licences }

@Composable
fun Launcher(
    model: LauncherModel,
    startsAtOnce: Boolean,
    askForAccess: () -> Unit,
    play: () -> Unit,
    shareLog: () -> Unit,
) = MaterialTheme(darkColorScheme(primary = Blood, background = Night, surface = Coal, onSurface = Bone)) {
    val time = rememberTime()
    // Where the player came from is where they go back to.
    var way by rememberSaveable { mutableStateOf(listOf(Screen.Home)) }
    val screen = way.last()
    fun open(next: Screen) { way = way + next }
    fun back() { if (way.size > 1) way = way.dropLast(1) }
    BackHandler(enabled = way.size > 1) { back() }

    val bite = remember { Animatable(0f) }
    val dark = remember { Animatable(0f) }
    val touch = LocalHapticFeedback.current
    val scope = rememberCoroutineScope()
    fun start() {
        if (dark.isRunning || bite.isRunning) return
        scope.launch {
            bite.animateTo(-.22f, tween(190))
            bite.animateTo(1f, tween(130, easing = FastOutLinearInEasing))
            touch.performHapticFeedback(HapticFeedbackType.LongPress)
            dark.animateTo(1f, tween(280, delayMillis = 90))
            play()
            // The game covers all this by now.
            delay(1500)
            bite.snapTo(0f)
            dark.snapTo(0f)
        }
    }

    var isWaitingToStart by rememberSaveable { mutableStateOf(startsAtOnce) }
    LaunchedEffect(model.isKnown) {
        if (model.isKnown && isWaitingToStart) {
            isWaitingToStart = false
            if (model.game != null) start()
        }
    }

    // A screen come back to is as it was left.
    val places = rememberSaveableStateHolder()
    BoxWithConstraints(Modifier.fillMaxSize().background(Night)) {
        val isWide = maxWidth > maxHeight
        Backdrop(time, if (isWide) Offset(.27f, .5f) else Offset(.5f, .33f))
        AnimatedContent(
            screen,
            transitionSpec = {
                val side = if (targetState > initialState) 1 else -1
                (fadeIn(tween(260)) + slideInHorizontally(tween(300)) { side * it / 7 }) togetherWith
                    (fadeOut(tween(160)) + slideOutHorizontally(tween(300)) { -side * it / 7 })
            },
            label = "screen",
        ) { shown ->
            places.SaveableStateProvider(shown) {
                when (shown) {
                    Screen.Home -> Home(model, isWide, time, bite::value, askForAccess, ::start, ::open)
                    Screen.Settings -> Settings(model, isWide, ::back, ::open, shareLog)
                    Screen.Folders -> Folders(model.storage, ::back) { model.choose(it); back() }
                    Screen.Licences -> Licences(::back)
                }
            }
        }
        Box(Modifier.fillMaxSize().graphicsLayer { alpha = dark.value }.background(Color.Black))
        model.message?.let { Told(it, shareLog) { model.message = null } }
    }
}

@Composable
private fun Told(message: LauncherModel.Message, shareLog: () -> Unit, close: () -> Unit) = Dialog(close) {
    Column(
        Modifier.clip(Cut).background(Color(0xFF15100F)).border(1.dp, OldBlood, Cut).padding(22.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        Text(message.title, style = Heading)
        Text(message.text, Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()), style = Plain)
        Row(
            Modifier.align(Alignment.End),
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            if (message.hasLog) StoneButton(say("phone.log"), shareLog)
            StoneButton(say("home.close"), close)
        }
    }
}
