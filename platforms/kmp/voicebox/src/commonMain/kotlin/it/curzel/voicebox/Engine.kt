package it.curzel.voicebox

// the engine's door on each platform: Native (JNI) on Android, the C header on iOS. a handle is a Long.
internal expect object Engine {
    fun create(): Long
    fun free(h: Long)
    fun voice(h: Long, name: String): Boolean
    fun knob(h: Long, key: String, value: Float): Boolean
    fun lang(h: Long, code: String): Boolean
    fun seed(h: Long, seed: Int)
    fun sampleRate(h: Long, rate: Int)
    fun units(h: Long, bytes: ByteArray?): Boolean
    fun dictionary(h: Long, bytes: ByteArray?): Boolean
    fun speak(h: Long, text: String): FloatArray
    fun sampleRateOf(h: Long): Int
    fun duration(h: Long, text: String): Float
    fun phonemes(h: Long, text: String): String
}
