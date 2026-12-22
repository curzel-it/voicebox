// the reference take on a device: what platforms/ffi/tests/reference.rs pins, within the same tolerances.
package it.curzel.voicebox

import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import it.curzel.voicebox.voices.EnDictionary
import it.curzel.voicebox.voices.EnFemale
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import kotlin.math.abs

@RunWith(AndroidJUnit4::class)
class DeviceTest {
    private val count = 116_862
    private val energy = 204.8123455119641
    private val probes = floatArrayOf(0.13464002f, 0.055837315f, 0.031053096f, 0.028678063f, 0.0025374773f, -0.08685953f, 0.0018466421f, 0f)

    @Test
    fun theReferenceTake() {
        val context = InstrumentationRegistry.getInstrumentation().context
        VoiceBox(units = EnFemale.bytes(context), dictionary = EnDictionary.bytes(context)).use { vb ->
            val samples = vb.speak("Hull integrity at thirty percent.")
            assertEquals(44_100, vb.sampleRate)
            assertEquals(count, samples.size)
            val e = samples.fold(0.0) { sum, s -> sum + s.toDouble() * s }
            assertTrue("the reference take is a different loudness", abs(e / energy - 1) < 1e-5)
            probes.forEachIndexed { i, want -> assertEquals(want, samples[(i + 1) * samples.size / 9], 1e-4f) }
        }
    }

    @Test
    fun whatAHostPassesIsNeverFatal() {
        assertTrue(runCatching { VoiceBox(units = byteArrayOf(1, 2, 3)) }.isFailure)
        VoiceBox(voice = VoiceBox.Voice.AI).use { vb ->
            assertTrue(runCatching { vb.set("nope", 1f) }.isFailure)
            assertTrue(vb.speak("Systems nominal.").size > 10_000)
            assertTrue(vb.phonemes("hi.").startsWith("HH "))
        }
    }
}
