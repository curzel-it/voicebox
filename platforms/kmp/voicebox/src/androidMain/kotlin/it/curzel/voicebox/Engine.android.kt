package it.curzel.voicebox

internal actual object Engine {
    actual fun create(): Long = Native.create()
    actual fun free(h: Long) = Native.free(h)
    actual fun voice(h: Long, name: String): Boolean = Native.voice(h, name)
    actual fun knob(h: Long, key: String, value: Float): Boolean = Native.knob(h, key, value)
    actual fun lang(h: Long, code: String): Boolean = Native.lang(h, code)
    actual fun seed(h: Long, seed: Int) = Native.seed(h, seed)
    actual fun sampleRate(h: Long, rate: Int) = Native.sampleRate(h, rate)
    actual fun units(h: Long, bytes: ByteArray?): Boolean = Native.units(h, bytes)
    actual fun dictionary(h: Long, bytes: ByteArray?): Boolean = Native.dictionary(h, bytes)
    actual fun speak(h: Long, text: String): FloatArray = Native.speak(h, text)
    actual fun sampleRateOf(h: Long): Int = Native.sampleRateOf(h)
    actual fun duration(h: Long, text: String): Float = Native.duration(h, text)
    actual fun phonemes(h: Long, text: String): String = Native.phonemes(h, text)
}
