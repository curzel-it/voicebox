// the Kotlin half of jni/src/lib.rs: one external per Java_it_curzel_voicebox_Native_* there. shared with platforms/kmp.
package it.curzel.voicebox

internal object Native {
    init {
        System.loadLibrary("voicebox_jni")
    }

    @JvmStatic external fun create(): Long
    @JvmStatic external fun free(h: Long)
    @JvmStatic external fun voice(h: Long, name: String): Boolean
    @JvmStatic external fun knob(h: Long, key: String, value: Float): Boolean
    @JvmStatic external fun lang(h: Long, code: String): Boolean
    @JvmStatic external fun seed(h: Long, seed: Int)
    @JvmStatic external fun sampleRate(h: Long, rate: Int)
    @JvmStatic external fun units(h: Long, bytes: ByteArray?): Boolean
    @JvmStatic external fun dictionary(h: Long, bytes: ByteArray?): Boolean
    @JvmStatic external fun speak(h: Long, text: String): FloatArray
    @JvmStatic external fun sampleRateOf(h: Long): Int
    @JvmStatic external fun duration(h: Long, text: String): Float
    @JvmStatic external fun phonemes(h: Long, text: String): String
}
