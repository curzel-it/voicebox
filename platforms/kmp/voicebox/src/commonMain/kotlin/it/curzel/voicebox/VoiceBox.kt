// VoiceBox for Kotlin Multiplatform: one class over the engine, the same on Android and iOS. It carries no voices: pass any .vbu/.vbd as bytes
// (on Android the platforms/android :voice-* modules hand them over; on iOS add the files to the app bundle).
//
//   val vb = VoiceBox(units = enFemaleBytes, dictionary = enDictionaryBytes)
//   val samples = vb.speak("Hull integrity at thirty percent.")   // FloatArray, mono, at vb.sampleRate
//   vb.close()
package it.curzel.voicebox

class VoiceBox(
    voice: Voice = Voice.WOMAN,
    language: Language = Language.ENGLISH,
    units: ByteArray? = null,
    dictionary: ByteArray? = null,
    seed: Int? = null,
    sampleRate: Int? = null,
) : AutoCloseable {
    enum class Voice(internal val code: String) { MAN("man"), WOMAN("woman"), AI("ai") }
    enum class Language(internal val code: String) { ENGLISH("en"), ITALIAN("it") }

    private var h: Long = Engine.create()

    init {
        Engine.voice(h, voice.code)
        Engine.lang(h, language.code)
        try {
            require(units == null || Engine.units(h, units)) { "units are not a unit voice" }
            require(dictionary == null || Engine.dictionary(h, dictionary)) { "dictionary is not a dictionary" }
        } catch (e: IllegalArgumentException) {
            close()
            throw e
        }
        seed?.let { Engine.seed(h, it) }
        sampleRate?.let { Engine.sampleRate(h, it) }
    }

    /** one voice knob by its field name: f0, rate, tract, range, jitter, shimmer, breath, ... */
    fun set(knob: String, value: Float) {
        require(Engine.knob(live(), knob, value)) { "no knob $knob" }
    }

    /** the text, said: mono samples at [sampleRate]. */
    fun speak(text: String): FloatArray = Engine.speak(live(), text)

    /** the rate the last [speak] came out at, in Hz. */
    val sampleRate: Int get() = Engine.sampleRateOf(live())

    /** how long saying it would take, in seconds, without a sample made. */
    fun duration(text: String): Float = Engine.duration(live(), text)

    /** the phonemes it would be said with, space separated, "/" for a pause. */
    fun phonemes(text: String): String = Engine.phonemes(live(), text)

    override fun close() {
        if (h != 0L) Engine.free(h)
        h = 0L
    }

    private fun live(): Long = h.also { check(it != 0L) { "this VoiceBox is closed" } }
}
