//! Platform glue: data directory and RECORD_AUDIO runtime permission.

use std::path::PathBuf;

#[cfg(target_os = "android")]
use std::sync::OnceLock;

#[cfg(target_os = "android")]
static ANDROID_APP: OnceLock<winit::platform::android::activity::AndroidApp> = OnceLock::new();

#[cfg(target_os = "android")]
pub fn set_android_app(app: winit::platform::android::activity::AndroidApp) {
    let _ = ANDROID_APP.set(app);
}

pub fn data_dir() -> PathBuf {
    #[cfg(target_os = "android")]
    return ANDROID_APP
        .get()
        .and_then(|a| a.internal_data_path())
        .unwrap_or_else(|| PathBuf::from("/data/local/tmp"));
    #[cfg(not(target_os = "android"))]
    PathBuf::from("./magic-gestures-data")
}

pub fn ensure_record_permission() -> Result<bool, String> {
    #[cfg(target_os = "android")]
    return android_check_and_request();
    #[cfg(not(target_os = "android"))]
    Ok(true)
}

#[cfg(target_os = "android")]
fn android_check_and_request() -> Result<bool, String> {
    use jni::objects::{JObject, JValue};

    let app = ANDROID_APP.get().ok_or("android app not initialized")?;
    // `JavaVM::from_raw` returns the shared VM singleton; the activity pointer
    // is a global ref owned by winit, and `JObject` has no Drop side effects,
    // so wrapping it does not delete anything.
    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr() as *mut _) };
    let activity_ptr = app.activity_as_ptr() as jni::sys::jobject;

    vm.attach_current_thread(|env| -> jni::errors::Result<bool> {
        let activity = unsafe { JObject::from_raw(env, activity_ptr) };

        let perm = env.new_string("android.permission.RECORD_AUDIO")?;
        let res = env.call_method(
            &activity,
            jni::jni_str!("checkSelfPermission"),
            jni::jni_sig!("(Ljava/lang/String;)I"),
            &[JValue::Object(&perm)],
        )?;
        if res.i()? == 0 {
            return Ok(true);
        }
        let arr = env.new_object_array(1, jni::jni_str!("java/lang/String"), &perm)?;
        env.call_method(
            &activity,
            jni::jni_str!("requestPermissions"),
            jni::jni_sig!("([Ljava/lang/String;I)V"),
            &[JValue::Object(&arr), JValue::Int(1)],
        )?;
        Ok(false)
    })
    .map_err(|e: jni::errors::Error| e.to_string())
}
