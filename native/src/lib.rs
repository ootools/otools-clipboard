mod content;
mod event_sink;
pub mod ffi;
pub mod host_data;
mod legacy_history;
mod panic_guard;
pub mod protocol;
pub mod runtime;
pub mod store;
pub mod unified_history;

use host_data::{HostData, NativeDataApi};
use serde_json::{json, Value};
use std::sync::OnceLock;

static HOST_DATA: OnceLock<HostData> = OnceLock::new();

/// # Safety
/// The host must supply a readable ABI descriptor, valid token and live callbacks.
#[no_mangle]
pub unsafe extern "C" fn otools_plugin_bind_data(api: *const NativeDataApi) {
    if let Ok(host) = HostData::from_api(api) {
        let _ = HOST_DATA.set(host);
    }
}

fn runtime() -> &'static runtime::Runtime {
    static BOUND: OnceLock<runtime::Runtime> = OnceLock::new();
    static UNBOUND: OnceLock<runtime::Runtime> = OnceLock::new();
    match HOST_DATA.get() {
        Some(host) => BOUND.get_or_init(|| runtime::Runtime::with_host_data(host.clone())),
        None => UNBOUND.get_or_init(runtime::Runtime::new),
    }
}

#[no_mangle]
pub extern "C" fn otools_plugin_invoke(
    input_ptr: *const u8,
    input_len: usize,
    output_len: *mut usize,
) -> *mut u8 {
    ffi::guarded(input_ptr, input_len, output_len, |input| {
        let envelope: Value = serde_json::from_slice(input).map_err(|_| "invalidRequest")?;
        Ok(json!({"ok":true,"data":runtime().invoke(envelope)?}))
    })
}

#[no_mangle]
pub extern "C" fn otools_plugin_on_event(
    input_ptr: *const u8,
    input_len: usize,
    output_len: *mut usize,
) -> *mut u8 {
    ffi::guarded(input_ptr, input_len, output_len, |input| {
        let envelope: Value = serde_json::from_slice(input).map_err(|_| "invalidRequest")?;
        Ok(json!({"ok":true,"data":runtime().on_event(envelope)?}))
    })
}

#[no_mangle]
pub extern "C" fn otools_plugin_free(ptr: *mut u8, len: usize) {
    ot_plugin_ffi::free_response(ptr, len);
}
