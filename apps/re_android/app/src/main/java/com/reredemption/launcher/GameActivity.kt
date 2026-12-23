package com.reredemption.launcher

import android.app.NativeActivity
import android.os.Process

/** The game itself. Everything in it is done by the library. */
class GameActivity : NativeActivity() {
    override fun onDestroy() {
        // The library keeps what it had, and cannot start anew over it. If the game is still on, the
        // usual end would wait for it for ever.
        Process.killProcess(Process.myPid())
        super.onDestroy()
    }

    companion object {
        /** The folder with the game's files. */
        const val FOLDER = "com.reredemption.EXTRA_GAME_DATA_PATH"
    }
}
