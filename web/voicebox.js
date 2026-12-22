// VoiceBox for JavaScript: the C ABI of platforms/ffi, compiled to wasm, behind one class.
//
//   import { VoiceBox, fetchVoice } from "voicebox";
//   const vb = await VoiceBox.create({
//     voice: "woman",
//     units: await fetchVoice(new URL("voicebox/voices/en-female.vbu", import.meta.url)),
//     dictionary: await fetchVoice(new URL("voicebox/voices/en.vbd", import.meta.url)),
//   });
//   const samples = vb.speak("Hull integrity at thirty percent.");   // Float32Array, mono, at vb.sampleRate
//   vb.free();
//
// The engine carries no voices. Every file in voices/ is its own export; a bundler ships only the ones a host asks for.

const isNode = typeof process !== "undefined" && !!process.versions?.node;
let engine = null;

async function readBytes(source) {
  if (source instanceof Uint8Array) return source;
  if (source instanceof ArrayBuffer) return new Uint8Array(source);
  const url = source instanceof URL ? source : new URL(String(source), isNode ? `file://${process.cwd()}/` : location.href);
  if (isNode && url.protocol === "file:") {
    const { readFile } = await import("node:fs/promises");
    return new Uint8Array(await readFile(url));
  }
  const response = await fetch(url);
  if (!response.ok) throw new Error(`voicebox: ${url} answered ${response.status}`);
  return new Uint8Array(await response.arrayBuffer());
}

// a voice or dictionary file as bytes: a URL, a path (Node), or bytes already in hand.
export function fetchVoice(source) {
  return readBytes(source);
}

// loads the engine once; every VoiceBox shares it. `wasm` is the module's URL or bytes, voicebox.wasm beside this file if not given.
export async function loadEngine(wasm) {
  if (engine) return engine;
  const bytes = await readBytes(wasm ?? new URL("./voicebox.wasm", import.meta.url));
  const { instance } = await WebAssembly.instantiate(bytes, {});
  engine = instance.exports;
  return engine;
}

const encoder = new TextEncoder();
const decoder = new TextDecoder();

// bytes into the engine's memory for the length of one call.
function withBytes(x, bytes, call) {
  const ptr = x.vb_alloc(bytes.length);
  new Uint8Array(x.memory.buffer, ptr, bytes.length).set(bytes);
  try {
    return call(ptr, bytes.length);
  } finally {
    x.vb_free_bytes(ptr, bytes.length);
  }
}

const withText = (x, s, call) => withBytes(x, encoder.encode(s), call);

export class VoiceBox {
  // `voice` is man, woman or ai; `lang` en or it; `units` and `dictionary` are voice files as bytes; `knobs` any voice field by name.
  static async create(options = {}) {
    return new VoiceBox(await loadEngine(options.wasm), options);
  }

  constructor(x, { voice = "woman", lang = "en", units, dictionary, seed, sampleRate, knobs = {} } = {}) {
    this.x = x;
    this.h = x.vb_new();
    if (!withText(x, voice, (p, n) => x.vb_voice(this.h, p, n))) this.fail(`no voice called ${voice}`);
    if (!withText(x, lang, (p, n) => x.vb_lang(this.h, p, n))) this.fail(`no language ${lang}`);
    if (units && !withBytes(x, units, (p, n) => x.vb_units(this.h, p, n))) this.fail("units are not a unit voice");
    if (dictionary && !withBytes(x, dictionary, (p, n) => x.vb_dictionary(this.h, p, n)))
      this.fail("dictionary is not a dictionary");
    if (seed !== undefined) x.vb_seed(this.h, seed >>> 0);
    if (sampleRate !== undefined) x.vb_sample_rate(this.h, sampleRate >>> 0);
    for (const [key, value] of Object.entries(knobs)) this.set(key, value);
  }

  fail(message) {
    this.free();
    throw new Error(`voicebox: ${message}`);
  }

  // one voice knob by its field name: f0, rate, tract, range, jitter, shimmer, breath, ...
  set(knob, value) {
    if (!withText(this.x, knob, (p, n) => this.x.vb_knob(this.h, p, n, value))) throw new Error(`voicebox: no knob ${knob}`);
  }

  // the text, said: mono samples at this.sampleRate, a copy the host keeps.
  speak(text) {
    const n = withText(this.x, text, (p, len) => this.x.vb_speak(this.h, p, len));
    return new Float32Array(this.x.memory.buffer, this.x.vb_samples(this.h), n).slice();
  }

  // the rate the last speak's samples are at, in Hz.
  get sampleRate() {
    return this.x.vb_sample_rate_of(this.h);
  }

  // how long saying it would take, in seconds, without a sample made.
  duration(text) {
    return withText(this.x, text, (p, n) => this.x.vb_duration(this.h, p, n));
  }

  // the phonemes it would be said with, space separated, "/" for a pause.
  phonemes(text) {
    const ptr = withText(this.x, text, (p, n) => this.x.vb_phonemes(this.h, p, n));
    return decoder.decode(new Uint8Array(this.x.memory.buffer, ptr, this.x.vb_out_len(this.h)));
  }

  free() {
    if (this.h) this.x.vb_free(this.h);
    this.h = 0;
  }
}
