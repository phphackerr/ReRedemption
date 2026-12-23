package com.reredemption.launcher

/** What the game's library does for the launcher. */
object Engine {
    init {
        System.loadLibrary("re_app")
    }

    /** Whether [folder] has what the game cannot do without. */
    external fun isGame(folder: String): Boolean

    /** The settings of the game in [folder]: see [Setting.parse]. */
    external fun settings(folder: String): String

    /** The setting [id] as it would be with another value. */
    external fun preview(folder: String, id: String, value: Float): String

    /** Changes a setting; returns what went wrong, or nothing. */
    external fun change(folder: String, id: String, value: Float): String
}

/** One line of a page of settings. */
data class Setting(
    val page: String,
    val id: String,
    val label: String,
    val note: String,
    /** A switch is on when this is not zero; for a choice it is the place of the chosen one. */
    val value: Float,
    /** It has no effect with the other settings as they are. */
    val idle: Boolean,
    val kind: Kind,
) {
    sealed interface Kind {
        data object Toggle : Kind
        data class Slider(val from: Float, val to: Float, val step: Float, val shown: String) : Kind
        data class Choice(val options: List<String>) : Kind
    }

    companion object {
        fun parse(text: String): List<Setting> = text.lines().filter { it.isNotEmpty() }.mapNotNull(::one)

        private fun one(line: String): Setting? {
            val parts = line.split('\t')
            if (parts.size < 7) return null
            val rest = parts.drop(7)
            val kind = when (parts[6]) {
                "toggle" -> Kind.Toggle
                "slider" -> Kind.Slider(rest[0].toFloat(), rest[1].toFloat(), rest[2].toFloat(), rest[3])
                "choice" -> Kind.Choice(rest)
                else -> return null
            }
            return Setting(parts[0], parts[1], parts[2], parts[3], parts[4].toFloat(), parts[5] == "1", kind)
        }
    }
}
