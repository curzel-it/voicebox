import org.jetbrains.kotlin.gradle.targets.native.tasks.KotlinNativeSimulatorTest

// VoiceBox for Kotlin Multiplatform: the same engine binaries as the native packages. Android loads the JNI glue
// tools/build-android.sh builds (platforms/android); iOS links the static library tools/build-apple.sh puts in
// VoiceBoxFFI.xcframework, through platforms/apple/include/VoiceBoxFFI/voicebox.h. No voices in here: a host passes the bytes.
plugins {
    alias(libs.plugins.kotlin.multiplatform)
    alias(libs.plugins.android.library)
}

val root = layout.projectDirectory.dir("../../..")
val androidSrc = root.dir("platforms/android/voicebox/src")
val apple = root.dir("platforms/apple")
val xcframework = apple.dir("VoiceBoxFFI.xcframework")

group = "it.curzel.voicebox"
// the version lives in the root Cargo.toml and nothing else.
version = Regex("""(?m)^version = "(.*)"""").find(root.file("Cargo.toml").asFile.readText())!!.groupValues[1]

kotlin {
    androidTarget { publishLibraryVariants("release") }
    listOf(
        iosArm64() to "ios-arm64",
        iosSimulatorArm64() to "ios-arm64_x86_64-simulator",
    ).forEach { (target, slice) ->
        target.compilations.getByName("main").cinterops.create("voicebox") {
            definitionFile.set(project.file("src/nativeInterop/cinterop/voicebox.def"))
            includeDirs(apple.dir("include/VoiceBoxFFI"))
            extraOpts("-libraryPath", xcframework.dir(slice).asFile.path)
        }
    }

    sourceSets {
        // Native.kt is the Android library's own: the same JNI symbols, the same .so.
        androidMain.get().kotlin.srcDir(androidSrc.dir("native/kotlin"))
        iosTest.dependencies { implementation(kotlin("test")) }
    }

    compilerOptions { freeCompilerArgs.add("-Xexpect-actual-classes") }
}

// the simulator test reads the voices straight from the repository.
tasks.withType<KotlinNativeSimulatorTest>().configureEach {
    environment("SIMCTL_CHILD_VOICEBOX_VOICES", root.dir("voices").asFile.path)
}

android {
    namespace = "it.curzel.voicebox"
    compileSdk = 36
    defaultConfig {
        minSdk = 24
        consumerProguardFiles(root.file("platforms/android/voicebox/consumer-rules.pro"))
    }
    sourceSets.getByName("main").jniLibs.srcDir(androidSrc.dir("main/jniLibs"))
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}
