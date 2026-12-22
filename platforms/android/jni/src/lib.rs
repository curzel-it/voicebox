//! The JNI side of `it.curzel.voicebox.Native`: each call goes through the C door (`voicebox_ffi`), as Swift and the wasm do.
//! A handle is the door's pointer kept in a Kotlin `Long`.
use jni::objects::{JByteArray, JClass, JString};
use jni::sys::{jboolean, jfloat, jfloatArray, jint, jlong, jstring};
use jni::JNIEnv;
use voicebox_ffi::*;

fn host(h: jlong) -> *mut Host {
    h as *mut Host
}

fn text(env: &mut JNIEnv, s: &JString) -> String {
    if s.is_null() {
        return String::new();
    }
    env.get_string(s).map(String::from).unwrap_or_default()
}

fn with_text<R>(env: &mut JNIEnv, s: &JString, call: impl FnOnce(*const u8, usize) -> R) -> R {
    let s = text(env, s);
    call(s.as_ptr(), s.len())
}

fn with_bytes<R>(env: &mut JNIEnv, b: &JByteArray, call: impl FnOnce(*const u8, usize) -> R) -> R {
    let bytes = if b.is_null() {
        Vec::new()
    } else {
        env.convert_byte_array(b).unwrap_or_default()
    };
    call(bytes.as_ptr(), bytes.len())
}

#[no_mangle]
pub extern "system" fn Java_it_curzel_voicebox_Native_create(_: JNIEnv, _: JClass) -> jlong {
    vb_new() as jlong
}

#[no_mangle]
pub extern "system" fn Java_it_curzel_voicebox_Native_free(_: JNIEnv, _: JClass, h: jlong) {
    unsafe { vb_free(host(h)) }
}

#[no_mangle]
pub extern "system" fn Java_it_curzel_voicebox_Native_voice(
    mut env: JNIEnv,
    _: JClass,
    h: jlong,
    name: JString,
) -> jboolean {
    with_text(&mut env, &name, |p, n| vb_voice(host(h), p, n)) as jboolean
}

#[no_mangle]
pub extern "system" fn Java_it_curzel_voicebox_Native_knob(
    mut env: JNIEnv,
    _: JClass,
    h: jlong,
    key: JString,
    value: jfloat,
) -> jboolean {
    with_text(&mut env, &key, |p, n| vb_knob(host(h), p, n, value)) as jboolean
}

#[no_mangle]
pub extern "system" fn Java_it_curzel_voicebox_Native_lang(
    mut env: JNIEnv,
    _: JClass,
    h: jlong,
    code: JString,
) -> jboolean {
    with_text(&mut env, &code, |p, n| vb_lang(host(h), p, n)) as jboolean
}

#[no_mangle]
pub extern "system" fn Java_it_curzel_voicebox_Native_seed(
    _: JNIEnv,
    _: JClass,
    h: jlong,
    seed: jint,
) {
    vb_seed(host(h), seed as u32);
}

#[no_mangle]
pub extern "system" fn Java_it_curzel_voicebox_Native_sampleRate(
    _: JNIEnv,
    _: JClass,
    h: jlong,
    rate: jint,
) {
    vb_sample_rate(host(h), rate as u32);
}

#[no_mangle]
pub extern "system" fn Java_it_curzel_voicebox_Native_units(
    mut env: JNIEnv,
    _: JClass,
    h: jlong,
    bytes: JByteArray,
) -> jboolean {
    with_bytes(&mut env, &bytes, |p, n| vb_units(host(h), p, n)) as jboolean
}

#[no_mangle]
pub extern "system" fn Java_it_curzel_voicebox_Native_dictionary(
    mut env: JNIEnv,
    _: JClass,
    h: jlong,
    bytes: JByteArray,
) -> jboolean {
    with_bytes(&mut env, &bytes, |p, n| vb_dictionary(host(h), p, n)) as jboolean
}

#[no_mangle]
pub extern "system" fn Java_it_curzel_voicebox_Native_speak(
    mut env: JNIEnv,
    _: JClass,
    h: jlong,
    line: JString,
) -> jfloatArray {
    let n = with_text(&mut env, &line, |p, n| vb_speak(host(h), p, n));
    let samples = if n == 0 {
        &[][..]
    } else {
        unsafe { std::slice::from_raw_parts(vb_samples(host(h)), n) }
    };
    let Ok(out) = env.new_float_array(n as i32) else {
        return std::ptr::null_mut();
    };
    if env.set_float_array_region(&out, 0, samples).is_err() {
        return std::ptr::null_mut();
    }
    out.into_raw()
}

#[no_mangle]
pub extern "system" fn Java_it_curzel_voicebox_Native_sampleRateOf(
    _: JNIEnv,
    _: JClass,
    h: jlong,
) -> jint {
    vb_sample_rate_of(host(h)) as jint
}

#[no_mangle]
pub extern "system" fn Java_it_curzel_voicebox_Native_duration(
    mut env: JNIEnv,
    _: JClass,
    h: jlong,
    line: JString,
) -> jfloat {
    with_text(&mut env, &line, |p, n| vb_duration(host(h), p, n))
}

#[no_mangle]
pub extern "system" fn Java_it_curzel_voicebox_Native_phonemes(
    mut env: JNIEnv,
    _: JClass,
    h: jlong,
    line: JString,
) -> jstring {
    let p = with_text(&mut env, &line, |p, n| vb_phonemes(host(h), p, n));
    let said = if p.is_null() {
        ""
    } else {
        let bytes = unsafe { std::slice::from_raw_parts(p, vb_out_len(host(h))) };
        std::str::from_utf8(bytes).unwrap_or("")
    };
    env.new_string(said)
        .map_or(std::ptr::null_mut(), |s| s.into_raw())
}
