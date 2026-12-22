// VoiceBox for Android: the Rust engine (jniLibs, built by tools/build-android.sh from jni/) behind one Kotlin class. No voices in here: add :voice-* modules.
plugins {
    alias(libs.plugins.android.library)
}

android {
    namespace = "it.curzel.voicebox"
    compileSdk = 36
    defaultConfig {
        minSdk = 24
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        consumerProguardFiles("consumer-rules.pro")
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

// Native.kt sits apart so the KMP package (platforms/kmp) can build the same JNI half.
extensions.getByType<com.android.build.api.dsl.LibraryExtension>().sourceSets.getByName("main").kotlin.directories.add("src/native/kotlin")

dependencies {
    androidTestImplementation(project(":voice-en-female"))
    androidTestImplementation(project(":voice-en-dictionary"))
    androidTestImplementation("androidx.test.ext:junit:1.3.0")
    androidTestImplementation("androidx.test:runner:1.7.0")
}
