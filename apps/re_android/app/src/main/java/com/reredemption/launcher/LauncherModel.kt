package com.reredemption.launcher

import android.app.ActivityManager
import android.app.Application
import android.app.ApplicationExitInfo
import android.os.Build
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.edit
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File

/** What the launcher knows and remembers. */
@OptIn(ExperimentalCoroutinesApi::class)
class LauncherModel(private val app: Application) : AndroidViewModel(app) {
    val storage = Storage(app)
    private val memory = app.getSharedPreferences("launcher", Application.MODE_PRIVATE)

    /** Changes of the settings go one after another. */
    private val files = Dispatchers.IO.limitedParallelism(1)

    /** Whether everything below was found out at least once. */
    var isKnown by mutableStateOf(false)
        private set
    var hasAccess by mutableStateOf(false)
        private set

    /** The folder of the game, if it is there. */
    var game by mutableStateOf<String?>(null)
        private set

    /** The folder looked into while the game is searched for. */
    var searching by mutableStateOf<String?>(null)
        private set

    /** The games to choose from, if there are several. */
    var found by mutableStateOf<List<String>>(emptyList())
        private set
    var settings by mutableStateOf<List<Setting>>(emptyList())
        private set
    var startsAtOnce by mutableStateOf(memory.getBoolean(AT_ONCE, false))
        private set

    /** The code of the language the player has chosen; empty for that of the phone. */
    var language by mutableStateOf(memory.getString(LANGUAGE, null).orEmpty())
        private set

    /** Something the player has to be told. */
    var message by mutableStateOf<Message?>(null)

    data class Message(val title: String, val text: String, val hasLog: Boolean = false)

    private var search: Job? = null

    fun speak(code: String = language) {
        language = code
        memory.edit { putString(LANGUAGE, code) }
        Words.speak(code)
        val folder = game ?: return
        viewModelScope.launch { show(folder) }
    }

    /** Finds out what may have changed while the launcher was out of sight. */
    fun refresh() {
        viewModelScope.launch {
            val gainedAccess = storage.isOpen() && !hasAccess
            hasAccess = storage.isOpen()
            val folder = memory.getString(FOLDER, null)
            show(folder?.takeIf { withContext(files) { Engine.isGame(it) } })
            withContext(files) { whyGameEnded() }?.let { message = it }
            isKnown = true
            if (game == null && (gainedAccess || search == null)) search()
        }
    }

    fun search() {
        search?.cancel()
        found = emptyList()
        searching = ""
        search = viewModelScope.launch {
            val games = withContext(Dispatchers.IO) { storage.findGames { searching = it.path } }
            searching = null
            when (games.size) {
                0 -> {}
                1 -> choose(games.single())
                else -> found = games.map { it.path }
            }
        }
    }

    fun choose(folder: File) {
        search?.cancel()
        searching = null
        found = emptyList()
        memory.edit { putString(FOLDER, folder.path) }
        viewModelScope.launch { show(folder.path) }
    }

    private suspend fun show(folder: String?) {
        settings = folder?.let { withContext(files) { Setting.parse(Engine.settings(Words.language, it)) } }.orEmpty()
        game = folder
    }

    fun change(setting: Setting, value: Float) {
        val folder = game ?: return
        settings = settings.map { if (it.id == setting.id) it.copy(value = value) else it }
        viewModelScope.launch {
            val problem = withContext(files) { Engine.change(Words.language, folder, setting.id, value) }
            if (problem.isNotEmpty()) message = Message(say("phone.notSaved"), problem)
            show(folder)
        }
    }

    /** The value of a slider in words. */
    suspend fun preview(setting: Setting, value: Float): String? {
        val folder = game ?: return null
        val changed = withContext(files) { Setting.parse(Engine.preview(Words.language, folder, setting.id, value)) }
        return (changed.firstOrNull()?.kind as? Setting.Kind.Slider)?.shown
    }

    fun startAtOnce(on: Boolean) {
        startsAtOnce = on
        memory.edit { putBoolean(AT_ONCE, on) }
    }

    /** Remembers when the game was started, to tell its end from an earlier one. */
    fun starting() = memory.edit(commit = true) { putLong(STARTED, System.currentTimeMillis()) }

    private fun whyGameEnded(): Message? {
        val started = memory.getLong(STARTED, 0)
        if (started == 0L) return null
        val manager = app.getSystemService(ActivityManager::class.java)
        val isPlaying = manager.runningAppProcesses.orEmpty().any { it.processName.endsWith(GAME) }
        if (isPlaying) return null
        memory.edit { remove(STARTED) }

        val own = File(app.filesDir, "game-error.txt")
        val words = runCatching { own.readText() }.getOrNull()?.trim()
        own.delete()
        if (!words.isNullOrEmpty()) return Message(say("phone.error"), words, hasLog = true)
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) return null
        val end = manager.getHistoricalProcessExitReasons(app.packageName, 0, 8)
            .firstOrNull { it.processName.endsWith(GAME) && it.timestamp >= started }
        val text = when (end?.reason) {
            ApplicationExitInfo.REASON_LOW_MEMORY ->
                say("phone.cut.memory")
            ApplicationExitInfo.REASON_CRASH, ApplicationExitInfo.REASON_CRASH_NATIVE ->
                say("phone.cut.crash")
            ApplicationExitInfo.REASON_ANR -> say("phone.cut.stuck")
            else -> return null
        }
        return Message(say("phone.cut"), text, hasLog = true)
    }

    /** The last words of the game and the launcher. */
    suspend fun log(): String = withContext(Dispatchers.IO) {
        val reader = ProcessBuilder("logcat", "-d", "-v", "time", "-t", "1500").redirectErrorStream(true).start()
        // What is handed to another app must not be too long.
        reader.inputStream.bufferedReader().use { it.readText() }.takeLast(100_000)
    }

    private companion object {
        const val FOLDER = "folder"
        const val LANGUAGE = "language"
        const val AT_ONCE = "startAtOnce"
        const val STARTED = "started"
        const val GAME = ":game"
    }
}
