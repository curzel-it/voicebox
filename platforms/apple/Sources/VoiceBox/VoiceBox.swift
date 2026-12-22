// VoiceBox for Swift: one class over the C ABI. The engine carries no voices; add the VoiceBox<Voice> products you want, or pass any .vbu/.vbd as Data.
//
//   import VoiceBox
//   import VoiceBoxEnFemale
//   import VoiceBoxEnDictionary
//
//   let vb = try VoiceBox(voice: .woman, units: EnFemale.bytes, dictionary: EnDictionary.bytes)
//   let samples = vb.speak("Hull integrity at thirty percent.")   // [Float], mono, at vb.sampleRate

import Foundation
@_implementationOnly import VoiceBoxFFI

public enum VoiceBoxError: Error, Equatable {
    case notAUnitVoice
    case notADictionary
    case noSuchKnob(String)
}

public final class VoiceBox {
    public enum Voice: String { case man, woman, ai }
    public enum Language: String { case english = "en", italian = "it" }

    private let h: OpaquePointer

    public init(
        voice: Voice = .woman, language: Language = .english, units: Data? = nil,
        dictionary: Data? = nil, seed: UInt32? = nil, sampleRate: UInt32? = nil
    ) throws {
        h = vb_new()
        Self.withText(voice.rawValue) { _ = vb_voice(h, $0, $1) }
        Self.withText(language.rawValue) { _ = vb_lang(h, $0, $1) }
        // a throw from here on still runs deinit, which frees the handle.
        if let units, Self.withBytes(units, { vb_units(h, $0, $1) }) == 0 {
            throw VoiceBoxError.notAUnitVoice
        }
        if let dictionary, Self.withBytes(dictionary, { vb_dictionary(h, $0, $1) }) == 0 {
            throw VoiceBoxError.notADictionary
        }
        if let seed { vb_seed(h, seed) }
        if let sampleRate { vb_sample_rate(h, sampleRate) }
    }

    deinit { vb_free(h) }

    /// one voice knob by its field name: f0, rate, tract, range, jitter, shimmer, breath, ...
    public func set(knob: String, value: Float) throws {
        if Self.withText(knob, { vb_knob(h, $0, $1, value) }) == 0 { throw VoiceBoxError.noSuchKnob(knob) }
    }

    /// the text, said: mono samples at `sampleRate`.
    public func speak(_ text: String) -> [Float] {
        let n = Self.withText(text) { vb_speak(h, $0, $1) }
        guard n > 0, let p = vb_samples(h) else { return [] }
        return Array(UnsafeBufferPointer(start: p, count: n))
    }

    /// the rate the last `speak` came out at, in Hz.
    public var sampleRate: Int { Int(vb_sample_rate_of(h)) }

    /// how long saying it would take, in seconds, without a sample made.
    public func duration(_ text: String) -> Double {
        Double(Self.withText(text) { vb_duration(h, $0, $1) })
    }

    /// the phonemes it would be said with, space separated, "/" for a pause.
    public func phonemes(_ text: String) -> String {
        guard let p = Self.withText(text, { vb_phonemes(h, $0, $1) }) else { return "" }
        return String(decoding: UnsafeBufferPointer(start: p, count: vb_out_len(h)), as: UTF8.self)
    }

    private static let empty: [UInt8] = [0]

    private static func withText<R>(_ s: String, _ body: (UnsafePointer<UInt8>, Int) -> R) -> R {
        var s = s
        return s.withUTF8 { b in
            if let base = b.baseAddress { return body(base, b.count) }
            return empty.withUnsafeBufferPointer { body($0.baseAddress!, 0) }
        }
    }

    private static func withBytes<R>(_ d: Data, _ body: (UnsafePointer<UInt8>, Int) -> R) -> R {
        d.withUnsafeBytes { raw in
            if let base = raw.bindMemory(to: UInt8.self).baseAddress { return body(base, d.count) }
            return empty.withUnsafeBufferPointer { body($0.baseAddress!, 0) }
        }
    }
}
