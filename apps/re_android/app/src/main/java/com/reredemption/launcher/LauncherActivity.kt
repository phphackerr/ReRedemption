package com.reredemption.launcher

import android.Manifest
import android.content.ActivityNotFoundException
import android.content.Intent
import android.graphics.Color
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.viewModels
import androidx.lifecycle.lifecycleScope
import com.reredemption.launcher.ui.Launcher
import kotlinx.coroutines.launch

class LauncherActivity : ComponentActivity() {
    private val model: LauncherModel by viewModels()
    private val permission = registerForActivityResult(ActivityResultContracts.RequestPermission()) {
        model.refresh()
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge(SystemBarStyle.dark(Color.TRANSPARENT), SystemBarStyle.dark(Color.TRANSPARENT))
        // The language of the phone may have changed.
        model.speak()
        val isFirst = savedInstanceState == null
        setContent {
            Launcher(model, startsAtOnce = isFirst && model.startsAtOnce, ::askForAccess, ::play, ::shareLog)
        }
    }

    override fun onResume() {
        super.onResume()
        model.refresh()
    }

    private fun askForAccess() {
        val pages = model.storage.permissionPages()
        if (pages.isEmpty()) {
            permission.launch(Manifest.permission.WRITE_EXTERNAL_STORAGE)
            return
        }
        // Some phones lack the page of a single app.
        for (page in pages) {
            try {
                startActivity(page)
                return
            } catch (_: ActivityNotFoundException) {
            }
        }
        model.message = LauncherModel.Message(
            say("phone.noPage"),
            say("phone.noPage.note"),
        )
    }

    private fun play() {
        val folder = model.game ?: return
        model.starting()
        startActivity(Intent(this, GameActivity::class.java).putExtra(GameActivity.FOLDER, folder))
        @Suppress("DEPRECATION")
        overridePendingTransition(android.R.anim.fade_in, android.R.anim.fade_out)
    }

    private fun shareLog() {
        lifecycleScope.launch {
            val log = Intent(Intent.ACTION_SEND).setType("text/plain")
                .putExtra(Intent.EXTRA_SUBJECT, "ReRedemption log")
                .putExtra(Intent.EXTRA_TEXT, model.log())
            startActivity(Intent.createChooser(log, say("phone.log")))
        }
    }
}
