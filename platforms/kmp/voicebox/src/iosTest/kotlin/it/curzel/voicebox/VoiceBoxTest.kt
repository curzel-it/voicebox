// the reference take on the iOS simulator: what platforms/ffi/tests/reference.rs pins, within the same tolerances. Android runs the same through platforms/android's DeviceTest, over the same Native.kt.
package it.curzel.voicebox

import kotlin.math.abs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue



class VoiceBoxTest {
    private val count = 116_862
    private val energy = 204.8123455119641
    private val probes = floatArrayOf(0.13464002f, 0.055837315f, 0.031053096f, 0.028678063f, 0.0025374773f, -0.08685953f, 0.0018466421f, 0f)

    @Test
    fun theReferenceTake() {
        VoiceBox(units = voiceFile("en-female.vbu"), dictionary = voiceFile("en.vbd")).use { vb ->
            val samples = vb.speak("Hull integrity at thirty percent.")
            assertEquals(44_100, vb.sampleRate)
            assertEquals(count, samples.size)
            val e = samples.fold(0.0) { sum, s -> sum + s.toDouble() * s }
            assertTrue(abs(e / energy - 1) < 1e-5, "the reference take is a different loudness")
            probes.forEachIndexed { i, want -> assertTrue(abs(samples[(i + 1) * samples.size / 9] - want) < 1e-4f, "the reference take moved") }
        }
    }

    @Test
    fun whatAHostPassesIsNeverFatal() {
        assertFailsWith<IllegalArgumentException> { VoiceBox(units = byteArrayOf(1, 2, 3)) }
        VoiceBox(voice = VoiceBox.Voice.AI).use { vb ->
            assertFailsWith<IllegalArgumentException> { vb.set("nope", 1f) }
            assertTrue(vb.speak("Systems nominal.").size > 10_000)
            assertTrue(vb.phonemes("hi.").startsWith("HH "))
        }
        VoiceBox(language = VoiceBox.Language.ITALIAN, units = voiceFile("it-female.vbu")).use { vb ->
            assertTrue(vb.speak("Buongiorno a tutti.").size > 10_000)
        }
    }
}
