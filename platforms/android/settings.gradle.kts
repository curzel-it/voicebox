// VoiceBox for Android: the engine (:voicebox) and one module per voice (:voice-*). Include only the voices you use.
// The :voice-* lines are written by tools/voice-packs.sh from voices/; the rest of this file is by hand.
pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}
dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google()
        mavenCentral()
    }
}

rootProject.name = "voicebox-android"
include(":voicebox")
// voice packs: begin
include(":voice-en-female-rich")
include(":voice-en-female")
include(":voice-en-male-rich")
include(":voice-en-male")
include(":voice-it-female-rich")
include(":voice-it-female")
include(":voice-it-male-rich")
include(":voice-it-male")
include(":voice-en-dictionary")
include(":voice-it-dictionary")
// voice packs: end
