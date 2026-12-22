// the reference take in JavaScript: the same bits platforms/ffi/tests/reference.rs pins.
import assert from "node:assert/strict";
import { VoiceBox, fetchVoice } from "./voicebox.js";

// the reference take, as platforms/ffi/tests/reference.rs pins it: length, energy, eight samples.
const COUNT = 116862;
const ENERGY = 204.8123455119641;
const PROBES = [0.13464002, 0.055837315, 0.031053096, 0.028678063, 0.0025374773, -0.08685953, 0.0018466421, 0];
const voices = new URL("../voices/", import.meta.url);

const energy = (s) => s.reduce((sum, x) => sum + x * x, 0);
const probes = (s) => PROBES.map((_, i) => s[Math.floor(((i + 1) * s.length) / 9)]);

const vb = await VoiceBox.create({
  voice: "woman",
  units: await fetchVoice(new URL("en-female.vbu", voices)),
  dictionary: await fetchVoice(new URL("en.vbd", voices)),
});
const samples = vb.speak("Hull integrity at thirty percent.");
assert.equal(vb.sampleRate, 44100);
assert.equal(samples.length, COUNT, "the reference take is a different length");
assert.ok(Math.abs(energy(samples) / ENERGY - 1) < 1e-5, "the reference take is a different loudness");
probes(samples).forEach((got, i) => assert.ok(Math.abs(got - PROBES[i]) < 1e-4, `the reference take moved: ${got} for ${PROBES[i]}`));
assert.ok(vb.duration("hello there") > 0.3);
assert.match(vb.phonemes("hi."), /^HH .* \/$/);
assert.throws(() => vb.set("nope", 1));
vb.free();
await assert.rejects(VoiceBox.create({ voice: "robot" }));
await assert.rejects(VoiceBox.create({ units: new Uint8Array([1, 2, 3]) }));

const italian = await VoiceBox.create({ lang: "it", units: await fetchVoice(new URL("it-female.vbu", voices)) });
assert.ok(italian.speak("Buongiorno a tutti.").length > 10000);
italian.free();
const formant = await VoiceBox.create({ voice: "ai" });
assert.ok(formant.speak("Systems nominal.").length > 10000);
formant.free();
console.log(`ok: reference take, ${samples.length} samples, energy ${energy(samples).toFixed(6)}`);
