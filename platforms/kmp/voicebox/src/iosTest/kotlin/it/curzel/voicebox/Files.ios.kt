@file:OptIn(ExperimentalForeignApi::class)

package it.curzel.voicebox

import kotlinx.cinterop.*
import platform.Foundation.NSData
import platform.Foundation.NSProcessInfo
import platform.Foundation.dataWithContentsOfFile
import platform.posix.memcpy

// the repository's voices/, which the Gradle build hands the simulator as VOICEBOX_VOICES.
fun voiceFile(name: String): ByteArray {
    val dir = NSProcessInfo.processInfo.environment["VOICEBOX_VOICES"] as String
    val data = NSData.dataWithContentsOfFile("$dir/$name") ?: error("no $dir/$name")
    return ByteArray(data.length.toInt()).apply { usePinned { memcpy(it.addressOf(0), data.bytes, data.length) } }
}
