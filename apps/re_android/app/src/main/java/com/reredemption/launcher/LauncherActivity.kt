package com.reredemption.launcher

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.Shapes
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import java.io.File

class LauncherActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent {
            ReRedemptionLauncher()
        }
    }

    fun launchGame(gameData: File) {
        startActivity(Intent(this, RustGameActivity::class.java).apply {
            putExtra(EXTRA_GAME_DATA_PATH, gameData.absolutePath)
        })
    }

    companion object {
        const val EXTRA_GAME_DATA_PATH = "com.reredemption.EXTRA_GAME_DATA_PATH"
    }
}

@Composable
private fun ReRedemptionLauncher() {
    MaterialTheme(
        colorScheme = darkColorScheme(
            primary = Color(0xFFE6C46D),
            onPrimary = Color(0xFF261B00),
            secondary = Color(0xFF7BD7B5),
            onSecondary = Color(0xFF002117),
            tertiary = Color(0xFFAAB7FF),
            background = Color(0xFF101216),
            onBackground = Color(0xFFE7EAEE),
            surface = Color(0xFF171A20),
            onSurface = Color(0xFFE7EAEE),
            surfaceVariant = Color(0xFF222832),
            onSurfaceVariant = Color(0xFFC7CDD6),
            outline = Color(0xFF4F5967),
        ),
        shapes = Shapes(
            small = RoundedCornerShape(6.dp),
            medium = RoundedCornerShape(8.dp),
            large = RoundedCornerShape(8.dp),
        ),
    ) {
        LauncherScreen()
    }
}

@Composable
private fun LauncherScreen() {
    val context = LocalContext.current
    val activity = context as LauncherActivity
    var refreshKey by remember { mutableIntStateOf(0) }
    var copied by remember { mutableStateOf(false) }
    val gameData = remember(refreshKey) { defaultGameDataDir(context) }
    val ready = remember(refreshKey) { hasPragueChronicle(gameData) }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(MaterialTheme.colorScheme.background)
            .statusBarsPadding()
            .navigationBarsPadding()
            .padding(20.dp),
        contentAlignment = Alignment.Center,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState()),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Text(
                text = "ReRedemption",
                color = MaterialTheme.colorScheme.onBackground,
                style = MaterialTheme.typography.headlineLarge,
                fontWeight = FontWeight.Bold,
            )
            Text(
                text = "Android launcher",
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                style = MaterialTheme.typography.titleMedium,
            )

            StatusPanel(gameData = gameData, ready = ready, copied = copied)

            Button(
                onClick = { activity.launchGame(gameData) },
                modifier = Modifier
                    .fillMaxWidth()
                    .height(56.dp),
                colors = ButtonDefaults.buttonColors(
                    containerColor = MaterialTheme.colorScheme.primary,
                    contentColor = MaterialTheme.colorScheme.onPrimary,
                ),
                shape = RoundedCornerShape(8.dp),
            ) {
                Text(
                    text = if (ready) "Launch game" else "Launch anyway",
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold,
                )
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                OutlinedButton(
                    onClick = {
                        copyPath(context, gameData.absolutePath)
                        copied = true
                    },
                    modifier = Modifier
                        .weight(1f)
                        .height(50.dp),
                    shape = RoundedCornerShape(8.dp),
                ) {
                    Text("Copy path", maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
                OutlinedButton(
                    onClick = {
                        copied = false
                        refreshKey++
                    },
                    modifier = Modifier
                        .weight(1f)
                        .height(50.dp),
                    shape = RoundedCornerShape(8.dp),
                ) {
                    Text("Refresh")
                }
            }
        }
    }
}

@Composable
private fun StatusPanel(gameData: File, ready: Boolean, copied: Boolean) {
    Card(
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
        modifier = Modifier.fillMaxWidth(),
        shape = RoundedCornerShape(8.dp),
    ) {
        Column(
            modifier = Modifier.padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Surface(
                    color = if (ready) Color(0xFF174B36) else Color(0xFF4D3211),
                    contentColor = if (ready) Color(0xFF94F0C7) else Color(0xFFF0C071),
                    shape = RoundedCornerShape(6.dp),
                ) {
                    Text(
                        text = if (ready) "READY" else "MISSING",
                        modifier = Modifier.padding(horizontal = 10.dp, vertical = 6.dp),
                        style = MaterialTheme.typography.labelMedium,
                        fontWeight = FontWeight.Bold,
                    )
                }
                Spacer(modifier = Modifier.width(10.dp))
                Text(
                    text = if (ready) "Game files found" else "Game files not found",
                    color = MaterialTheme.colorScheme.onSurface,
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold,
                )
            }

            Text(
                text = gameData.absolutePath,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                style = MaterialTheme.typography.bodyMedium,
            )

            if (!ready) {
                Text(
                    text = "Copy the game files to this path, then tap Refresh.",
                    color = MaterialTheme.colorScheme.tertiary,
                    style = MaterialTheme.typography.bodyMedium,
                )
            }

            if (copied) {
                Text(
                    text = "Path copied",
                    color = MaterialTheme.colorScheme.secondary,
                    style = MaterialTheme.typography.labelLarge,
                    textAlign = TextAlign.Start,
                )
            }
        }
    }
}

private fun defaultGameDataDir(context: Context): File =
    File(context.getExternalFilesDir(null) ?: context.filesDir, "game")

private fun hasPragueChronicle(gameData: File): Boolean =
    File(File(gameData, "Chronicles"), "Prague.nsc").isFile

private fun copyPath(context: Context, path: String) {
    val clipboard = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
    clipboard.setPrimaryClip(ClipData.newPlainText("Game folder path", path))
}
