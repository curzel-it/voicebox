// kept in step with voicebox.js by hand.
export type VoiceName = "man" | "woman" | "ai";
export type Lang = "en" | "it";
export type Bytes = Uint8Array | ArrayBuffer;

export interface Options {
  voice?: VoiceName;
  lang?: Lang;
  /** a unit voice file (.vbu) as bytes; without one the formant tract speaks */
  units?: Bytes;
  /** a pronouncing dictionary (.vbd) as bytes, for English */
  dictionary?: Bytes;
  seed?: number;
  sampleRate?: number;
  /** any voice field by name: f0, rate, tract, range, jitter, shimmer, breath, ... */
  knobs?: Record<string, number>;
  /** where voicebox.wasm is, or its bytes; beside voicebox.js if not given */
  wasm?: URL | string | Bytes;
}

export declare function fetchVoice(source: URL | string | Bytes): Promise<Uint8Array>;
export declare function loadEngine(wasm?: URL | string | Bytes): Promise<WebAssembly.Exports>;

export declare class VoiceBox {
  static create(options?: Options): Promise<VoiceBox>;
  set(knob: string, value: number): void;
  /** mono samples at `sampleRate` */
  speak(text: string): Float32Array;
  readonly sampleRate: number;
  duration(text: string): number;
  phonemes(text: string): string;
  free(): void;
}
