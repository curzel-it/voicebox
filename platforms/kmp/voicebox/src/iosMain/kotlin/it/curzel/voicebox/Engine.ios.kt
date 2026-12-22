@file:OptIn(ExperimentalForeignApi::class)

package it.curzel.voicebox

import cnames.structs.vb_host
import kotlinx.cinterop.*
import voicebox.ffi.*

private val one = byteArrayOf(0)

private fun host(h: Long): CPointer<vb_host>? = h.toCPointer()

// bytes pinned for the length of one call; an empty array still has an address, which is never read.
private inline fun <R> bytes(b: ByteArray?, body: (CPointer<UByteVar>, ULong) -> R): R {
    val b = b ?: ByteArray(0)
    val room = if (b.isEmpty()) one else b
    return room.usePinned { body(it.addressOf(0).reinterpret(), b.size.toULong()) }
}

private inline fun <R> text(s: String, body: (CPointer<UByteVar>, ULong) -> R): R = bytes(s.encodeToByteArray(), body)

internal actual object Engine {
    actual fun create(): Long = vb_new().toLong()
    actual fun free(h: Long) = vb_free(host(h))
    actual fun voice(h: Long, name: String): Boolean = text(name) { p, n -> vb_voice(host(h), p, n) } == 1u
    actual fun knob(h: Long, key: String, value: Float): Boolean = text(key) { p, n -> vb_knob(host(h), p, n, value) } == 1u
    actual fun lang(h: Long, code: String): Boolean = text(code) { p, n -> vb_lang(host(h), p, n) } == 1u
    actual fun seed(h: Long, seed: Int) { vb_seed(host(h), seed.toUInt()) }
    actual fun sampleRate(h: Long, rate: Int) { vb_sample_rate(host(h), rate.toUInt()) }
    actual fun units(h: Long, bytes: ByteArray?): Boolean = bytes(bytes) { p, n -> vb_units(host(h), p, n) } == 1u
    actual fun dictionary(h: Long, bytes: ByteArray?): Boolean = bytes(bytes) { p, n -> vb_dictionary(host(h), p, n) } == 1u
    actual fun speak(h: Long, text: String): FloatArray {
        val n = text(text) { p, len -> vb_speak(host(h), p, len) }.toInt()
        val samples = vb_samples(host(h)) ?: return FloatArray(0)
        return FloatArray(n) { samples[it] }
    }
    actual fun sampleRateOf(h: Long): Int = vb_sample_rate_of(host(h)).toInt()
    actual fun duration(h: Long, text: String): Float = text(text) { p, n -> vb_duration(host(h), p, n) }
    actual fun phonemes(h: Long, text: String): String {
        val p = text(text) { t, n -> vb_phonemes(host(h), t, n) } ?: return ""
        return p.reinterpret<ByteVar>().readBytes(vb_out_len(host(h)).toInt()).decodeToString()
    }
}
