// VoiceBox for Android: one class over the Rust engine. The engine carries no voices; add the :voice-* modules you want, or pass any .vbu/.vbd as bytes.
//
//   val vb = VoiceBox(voice = VoiceBox.Voice.WOMAN, units = EnFemale.bytes(context), dictionary = EnDictionary.bytes(context))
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

    private var h: Long = Native.create()

    init {
        Native.voice(h, voice.code)
        Native.lang(h, language.code)
        try {
            require(units == null || Native.units(h, units)) { "units are not a unit voice" }
            require(dictionary == null || Native.dictionary(h, dictionary)) { "dictionary is not a dictionary" }
        } catch (e: IllegalArgumentException) {
            close()
            throw e
        }
        seed?.let { Native.seed(h, it) }
        sampleRate?.let { Native.sampleRate(h, it) }
    }

    /** one voice knob by its field name: f0, rate, tract, range, jitter, shimmer, breath, ... */
    fun set(knob: String, value: Float) {
        require(Native.knob(live(), knob, value)) { "no knob $knob" }
    }

    /** the text, said: mono samples at [sampleRate]. */
    fun speak(text: String): FloatArray = Native.speak(live(), text)

    /** the rate the last [speak] came out at, in Hz. */
    val sampleRate: Int get() = Native.sampleRateOf(live())

    /** how long saying it would take, in seconds, without a sample made. */
    fun duration(text: String): Float = Native.duration(live(), text)

    /** the phonemes it would be said with, space separated, "/" for a pause. */
    fun phonemes(text: String): String = Native.phonemes(live(), text)

    override fun close() {
        if (h != 0L) Native.free(h)
        h = 0L
    }

    private fun live(): Long = h.also { check(it != 0L) { "this VoiceBox is closed" } }
}
