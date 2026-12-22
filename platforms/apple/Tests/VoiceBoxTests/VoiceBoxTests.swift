// the reference take in Swift: what platforms/ffi/tests/reference.rs pins, within the same tolerances.
import XCTest
import VoiceBox
import VoiceBoxEnFemale
import VoiceBoxEnDictionary
import VoiceBoxItFemale

final class VoiceBoxTests: XCTestCase {
    let count = 116_862
    let energy = 204.812_345_511_964
    let probes: [Float] = [0.134_640_02, 0.055_837_315, 0.031_053_096, 0.028_678_063, 0.002_537_477_3, -0.086_859_53, 0.001_846_642_1, 0]

    func testTheReferenceTake() throws {
        let vb = try VoiceBox(voice: .woman, units: EnFemale.bytes, dictionary: EnDictionary.bytes)
        let samples = vb.speak("Hull integrity at thirty percent.")
        XCTAssertEqual(vb.sampleRate, 44_100)
        XCTAssertEqual(samples.count, count, "the reference take is a different length")
        let e = samples.reduce(0.0) { $0 + Double($1) * Double($1) }
        XCTAssertLessThan(abs(e / energy - 1), 1e-5, "the reference take is a different loudness")
        for (i, want) in probes.enumerated() {
            XCTAssertEqual(samples[(i + 1) * samples.count / 9], want, accuracy: 1e-4, "the reference take moved")
        }
    }

    func testWhatAHostPassesIsNeverFatal() throws {
        XCTAssertThrowsError(try VoiceBox(units: Data([1, 2, 3])))
        XCTAssertThrowsError(try VoiceBox(dictionary: Data("no".utf8)))
        let vb = try VoiceBox(voice: .ai)
        XCTAssertThrowsError(try vb.set(knob: "nope", value: 1))
        try vb.set(knob: "f0", value: 150)
        XCTAssertGreaterThan(vb.speak("Systems nominal.").count, 10_000)
        XCTAssertGreaterThan(vb.duration("hello there"), 0.3)
        XCTAssertTrue(vb.phonemes("hi.").hasPrefix("HH "))
        _ = vb.speak("")
    }

    func testSeveralVoicesAtOnce() throws {
        let en = try VoiceBox(voice: .woman, units: EnFemale.bytes, dictionary: EnDictionary.bytes)
        let it = try VoiceBox(voice: .woman, language: .italian, units: ItFemale.bytes)
        XCTAssertGreaterThan(it.speak("Buongiorno a tutti.").count, 10_000)
        XCTAssertEqual(en.speak("Hull integrity at thirty percent.").count, count)
    }
}
