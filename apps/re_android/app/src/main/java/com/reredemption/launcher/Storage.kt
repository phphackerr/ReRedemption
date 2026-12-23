package com.reredemption.launcher

import android.Manifest
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.os.storage.StorageManager
import android.provider.Settings
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import java.io.File

/** The phone's memory and the cards in it. */
class Storage(private val context: Context) {
    data class Volume(val name: String, val root: File)

    /** Whether the player has let the launcher see their files. */
    fun isOpen(): Boolean =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            Environment.isExternalStorageManager()
        } else {
            context.checkSelfPermission(Manifest.permission.WRITE_EXTERNAL_STORAGE) ==
                PackageManager.PERMISSION_GRANTED
        }

    /** The page of the phone's settings where the player lets the launcher see their files. */
    fun permissionPages(): List<Intent> =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            val own = Uri.parse("package:${context.packageName}")
            listOf(
                Intent(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION, own),
                Intent(Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION),
            )
        } else {
            emptyList()
        }

    fun volumes(): List<Volume> {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            val volumes = context.getSystemService(StorageManager::class.java).storageVolumes
            return volumes.mapNotNull { volume ->
                volume.directory?.let { Volume(volume.getDescription(context), it) }
            }
        }
        // The app's own folder on each of them is Android/data/<app>/files.
        val roots = context.getExternalFilesDirs(null).filterNotNull().mapNotNull {
            it.parentFile?.parentFile?.parentFile?.parentFile
        }
        return roots.mapIndexed { place, root ->
            Volume(if (place == 0) say("phone.folders.memory") else say("phone.folders.card", "name" to root.name), root)
        }
    }

    /** Looks for the game through all folders, telling of each on the way. */
    suspend fun findGames(visit: (File) -> Unit): List<File> {
        val found = mutableListOf<File>()
        // Its own folders can be seen without asking the player.
        val waiting = ArrayDeque(context.getExternalFilesDirs(null).filterNotNull().map { it to DEEPEST - 1 })
        if (isOpen()) waiting += volumes().map { it.root to 0 }
        while (waiting.isNotEmpty()) {
            currentCoroutineContext().ensureActive()
            val (folder, depth) = waiting.removeFirst()
            visit(folder)
            if (Engine.isGame(folder.path)) {
                found += folder
                continue
            }
            if (depth < DEEPEST) waiting += folders(folder).map { it to depth + 1 }
        }
        return found
    }

    companion object {
        private const val DEEPEST = 6

        /** The folders worth looking into, by name. */
        fun folders(folder: File): List<File> =
            folder.listFiles { file -> file.isDirectory && !file.isHidden && file.name != "Android" }
                .orEmpty()
                .sortedBy { it.name.lowercase() }
    }
}
