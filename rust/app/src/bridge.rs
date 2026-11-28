use jni::objects::{GlobalRef, JByteArray, JObject, JValue};
use jni::JavaVM;
use serde_json::Value;

/// One JNI handle to the Kotlin side.
///
/// The class is resolved through the Activity's class loader because
/// `android_main` runs on a native thread, where `FindClass` only sees the
/// system class path.
pub struct Bridge {
    vm: JavaVM,
    class: GlobalRef,
}

impl Bridge {
    pub fn new(app: &slint::android::AndroidApp) -> Result<Self, String> {
        let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }
            .map_err(|error| format!("JavaVM::from_raw: {error}"))?;
        let class = {
            let mut env = vm
                .attach_current_thread()
                .map_err(|error| format!("attach: {error}"))?;
            let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
            let loader = env
                .call_method(
                    &activity,
                    "getClassLoader",
                    "()Ljava/lang/ClassLoader;",
                    &[],
                )
                .map_err(|error| format!("getClassLoader: {error}"))?
                .l()
                .map_err(|error| format!("getClassLoader: {error}"))?;
            let name = env
                .new_string("com.c3tv.app.Bridge")
                .map_err(|error| format!("new_string: {error}"))?;
            let class = env
                .call_method(
                    &loader,
                    "loadClass",
                    "(Ljava/lang/String;)Ljava/lang/Class;",
                    &[JValue::Object(&name)],
                )
                .map_err(|error| format!("loadClass: {error}"))?
                .l()
                .map_err(|error| format!("loadClass: {error}"))?;
            env.new_global_ref(class)
                .map_err(|error| format!("new_global_ref: {error}"))?
        };
        Ok(Self { vm, class })
    }

    /// Starts the Compose UI. Kotlin posts the intent to the main looper.
    pub fn launch_main(&self) {
        let Ok(mut env) = self.vm.attach_current_thread() else {
            return;
        };
        let _ = env.call_static_method(&self.class, "launchMain", "()V", &[]);
        if env.exception_check().unwrap_or(false) {
            env.exception_clear().ok();
        }
    }

    pub fn call(&self, method: &str, mut params: Value) -> Result<Value, String> {
        let mut env = self
            .vm
            .attach_current_thread()
            .map_err(|error| format!("attach: {error}"))?;
        if let Value::Object(map) = &mut params {
            map.insert("method".to_string(), Value::String(method.to_string()));
        }
        let request = params.to_string();
        let request = env
            .new_string(&request)
            .map_err(|error| format!("new_string: {error}"))?;
        let result = env.call_static_method(
            &self.class,
            "call",
            "(Ljava/lang/String;)[B",
            &[JValue::Object(&request)],
        );
        if env.exception_check().unwrap_or(false) {
            env.exception_clear().ok();
            return Err("Bridge call threw an exception".to_string());
        }
        let value = result.map_err(|error| format!("call: {error}"))?;
        let object = value.l().map_err(|error| format!("result: {error}"))?;
        let bytes = env
            .convert_byte_array(JByteArray::from(object))
            .map_err(|error| format!("convert_byte_array: {error}"))?;
        let text = String::from_utf8_lossy(&bytes);
        let root: Value =
            serde_json::from_str(&text).map_err(|error| format!("response json: {error}"))?;
        if root
            .get("ok")
            .and_then(Value::as_bool)
            .unwrap_or(false)
        {
            Ok(root.get("data").cloned().unwrap_or(Value::Null))
        } else {
            Err(root
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or("Unknown bridge error")
                .to_string())
        }
    }
}
