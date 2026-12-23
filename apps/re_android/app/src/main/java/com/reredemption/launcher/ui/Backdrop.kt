package com.reredemption.launcher.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.res.painterResource
import com.reredemption.launcher.R
import kotlin.math.PI
import kotlin.math.sin
import kotlin.random.Random

/** The seconds since the launcher was opened. It stands still while the launcher is out of sight. */
@Composable
fun rememberTime(): State<Float> {
    val time = remember { mutableFloatStateOf(0f) }
    LaunchedEffect(Unit) {
        var last = withFrameNanos { it }
        while (true) {
            withFrameNanos {
                time.floatValue += ((it - last) / 1e9f).coerceAtMost(.1f)
                last = it
            }
        }
    }
    return time
}

/** Goes from -1 to 1 and back in [seconds]. */
private fun wave(time: Float, seconds: Float): Float = sin(time * 2 * PI.toFloat() / seconds)

private class Ember(random: Random) {
    val across = random.nextFloat()
    val start = random.nextFloat()
    val seconds = 9 + random.nextFloat() * 14
    val sway = .01f + random.nextFloat() * .03f
    val size = .8f + random.nextFloat() * 1.8f
    val glow = .25f + random.nextFloat() * .55f
}

/** Darkness with a glow of blood in it, around [glowAt], and embers going up. */
@Composable
fun Backdrop(time: State<Float>, glowAt: Offset, modifier: Modifier = Modifier) {
    val embers = remember { Random(7).let { random -> List(34) { Ember(random) } } }
    Canvas(modifier.fillMaxSize()) {
        drawRect(Night)
        val now = time.value
        val center = Offset(size.width * glowAt.x, size.height * glowAt.y)
        val radius = size.maxDimension * (.52f + .03f * wave(now, 6f))
        val strength = .62f + .1f * wave(now, 6f)
        drawRect(
            Brush.radialGradient(
                0f to Color(0xFF6B0A12).copy(alpha = strength),
                .45f to Color(0xFF2E060A).copy(alpha = strength * .8f),
                1f to Color.Transparent,
                center = center,
                radius = radius,
            ),
        )
        for (ember in embers) {
            val age = (now / ember.seconds + ember.start) % 1f
            val x = ember.across + ember.sway * sin(age * 9f + ember.start * 6f)
            // It lights up, and dies away before it is at the top.
            val light = (age * 5f).coerceAtMost(1f) * (1f - age) * ember.glow
            val at = Offset(size.width * x, size.height * (1.02f - age * .95f))
            drawCircle(FreshBlood.copy(alpha = light * .25f), ember.size * density * 3f, at)
            drawCircle(Color(0xFFFF9A6B).copy(alpha = light), ember.size * density * .8f, at)
        }
        drawRect(Brush.verticalGradient(.6f to Color.Transparent, 1f to Night.copy(alpha = .85f)))
    }
}

/** The fangs around the letter. They breathe, and close as [bite] goes to 1. */
@Composable
fun Emblem(time: State<Float>, bite: () -> Float, modifier: Modifier = Modifier) {
    @Composable
    fun part(picture: Int, move: androidx.compose.ui.graphics.GraphicsLayerScope.() -> Unit) = Image(
        painterResource(picture),
        contentDescription = null,
        modifier = Modifier.fillMaxSize().graphicsLayer(move),
    )
    Box(modifier.aspectRatio(795f / 958f)) {
        fun shift() = .115f * bite() + .006f * wave(time.value, 5f)
        part(R.drawable.letter) {
            alpha = .93f + .07f * wave(time.value, 2.5f)
            scaleX = 1f - .06f * bite().coerceAtLeast(0f)
            scaleY = scaleX
        }
        part(R.drawable.jaw_lower) { translationY = -size.height * shift() }
        part(R.drawable.jaw_upper) { translationY = size.height * shift() }
    }
}
