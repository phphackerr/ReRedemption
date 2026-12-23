package com.reredemption.launcher

import android.os.LocaleList
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue

/**
 * What the launcher says, in the language of the player. The texts are in `apps/re_app/languages`,
 * together with those of the launcher on computers, and come out of the game's library.
 */
object Words {
    data class Language(val code: String, val name: String)

    /** All there are to choose from. */
    val languages: List<Language> by lazy { pairs(Engine.languages()).map { (code, name) -> Language(code, name) } }

    /** The code of the language that is spoken. */
    var language by mutableStateOf("")
        private set
    private var texts by mutableStateOf(emptyMap<String, String>())

    /** Speaks the language with the code [chosen], or that of the phone if there is no such one. */
    fun speak(chosen: String) {
        val next = Engine.language(chosen, LocaleList.getDefault().toLanguageTags())
        if (next == language) return
        texts = pairs(Engine.texts(next)).toMap()
        language = next
    }

    operator fun get(key: String): String = texts[key] ?: key

    private fun pairs(text: String): List<Pair<String, String>> =
        text.lines().filter { '\t' in it }.map { it.substringBefore('\t') to it.substringAfter('\t') }
}

/** The text called [key], with the words in curly brackets filled in. */
fun say(key: String, vararg words: Pair<String, String>): String =
    words.fold(Words[key]) { text, (name, word) -> text.replace("{$name}", word) }
