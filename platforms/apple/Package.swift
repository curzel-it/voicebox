// swift-tools-version:5.9
// VoiceBox for Swift: the engine (VoiceBox) and one product per voice. Add only the voices you use.
// The VoiceBox<Voice> products are written by tools/voice-packs.sh from voices/; the rest of this file is by hand.
import PackageDescription

let package = Package(
    name: "VoiceBox",
    platforms: [.iOS(.v15), .macOS(.v12)],
    products: [
        .library(name: "VoiceBox", targets: ["VoiceBox"]),
        // voice products: begin
        .library(name: "VoiceBoxEnFemaleRich", targets: ["VoiceBoxEnFemaleRich"]),
        .library(name: "VoiceBoxEnFemale", targets: ["VoiceBoxEnFemale"]),
        .library(name: "VoiceBoxEnMaleRich", targets: ["VoiceBoxEnMaleRich"]),
        .library(name: "VoiceBoxEnMale", targets: ["VoiceBoxEnMale"]),
        .library(name: "VoiceBoxItFemaleRich", targets: ["VoiceBoxItFemaleRich"]),
        .library(name: "VoiceBoxItFemale", targets: ["VoiceBoxItFemale"]),
        .library(name: "VoiceBoxItMaleRich", targets: ["VoiceBoxItMaleRich"]),
        .library(name: "VoiceBoxItMale", targets: ["VoiceBoxItMale"]),
        .library(name: "VoiceBoxEnDictionary", targets: ["VoiceBoxEnDictionary"]),
        .library(name: "VoiceBoxItDictionary", targets: ["VoiceBoxItDictionary"]),
        // voice products: end
    ],
    targets: [
        .binaryTarget(name: "VoiceBoxFFI", path: "VoiceBoxFFI.xcframework"),
        .target(name: "VoiceBox", dependencies: ["VoiceBoxFFI"], path: "Sources/VoiceBox"),
        // voice targets: begin
        .target(name: "VoiceBoxEnFemaleRich", path: "Sources/VoiceBoxEnFemaleRich", resources: [.copy("en-female-rich.vbu")]),
        .target(name: "VoiceBoxEnFemale", path: "Sources/VoiceBoxEnFemale", resources: [.copy("en-female.vbu")]),
        .target(name: "VoiceBoxEnMaleRich", path: "Sources/VoiceBoxEnMaleRich", resources: [.copy("en-male-rich.vbu")]),
        .target(name: "VoiceBoxEnMale", path: "Sources/VoiceBoxEnMale", resources: [.copy("en-male.vbu")]),
        .target(name: "VoiceBoxItFemaleRich", path: "Sources/VoiceBoxItFemaleRich", resources: [.copy("it-female-rich.vbu")]),
        .target(name: "VoiceBoxItFemale", path: "Sources/VoiceBoxItFemale", resources: [.copy("it-female.vbu")]),
        .target(name: "VoiceBoxItMaleRich", path: "Sources/VoiceBoxItMaleRich", resources: [.copy("it-male-rich.vbu")]),
        .target(name: "VoiceBoxItMale", path: "Sources/VoiceBoxItMale", resources: [.copy("it-male.vbu")]),
        .target(name: "VoiceBoxEnDictionary", path: "Sources/VoiceBoxEnDictionary", resources: [.copy("en.vbd")]),
        .target(name: "VoiceBoxItDictionary", path: "Sources/VoiceBoxItDictionary", resources: [.copy("it.vbd")]),
        // voice targets: end
        .testTarget(
            name: "VoiceBoxTests",
            dependencies: ["VoiceBox", "VoiceBoxEnFemale", "VoiceBoxEnDictionary", "VoiceBoxItFemale"],
            path: "Tests/VoiceBoxTests"
        ),
    ]
)
