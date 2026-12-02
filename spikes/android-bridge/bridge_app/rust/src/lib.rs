pub mod api;
mod frb_generated;
mod shared;

/// The JavaVM context step. cpal's AAudio host reads the Android context through `ndk_context` (for the device list), and
/// nothing in a Flutter app sets it. MainActivity calls this once with its Context before Dart loads the library.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_com_example_bridge_1app_MainActivity_nativeInit(
    env: *mut jni_sys::JNIEnv,
    _class: jni_sys::jclass,
    context: jni_sys::jobject,
) {
    unsafe {
        let mut vm: *mut jni_sys::JavaVM = std::ptr::null_mut();
        let get_vm = (**env).GetJavaVM.expect("GetJavaVM");
        get_vm(env, &mut vm);
        let new_global = (**env).NewGlobalRef.expect("NewGlobalRef");
        let ctx = new_global(env, context);
        // Both stay alive for the life of the process.
        ndk_context::initialize_android_context(vm.cast(), ctx.cast());
    }
}
