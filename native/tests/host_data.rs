use otools_clipboard_native::host_data::{HostData, NativeDataApi};
use serde_json::{json, Value};

unsafe extern "C" fn invoke(input: *const u8, len: usize, out: *mut usize) -> *mut u8 {
    let envelope: Value = serde_json::from_slice(std::slice::from_raw_parts(input, len)).unwrap();
    let response = match (
        envelope["token"].as_str(),
        envelope["request"]["method"].as_str(),
    ) {
        (Some("unbound-old-host"), _) => {
            json!({"ok":false,"error":{"code":"invalidRequest","message":"unknown method"}})
        }
        (Some("session-token"), Some("capabilities")) => {
            json!({"ok":true,"data":{"version":1,"data":["get","list","put","remove"],"attachments":{"methods":["attachmentImportImage","attachmentRead"],"maxBytes":26214400,"reuseIdentical":true},"maxRequestBytes":41943040,"maxResponseBytes":41943040,"listOmitDataFields":true}})
        }
        (Some("session-token"), Some("get")) => json!({"ok":true,"data":null}),
        (Some("session-token"), Some("put")) => {
            json!({"ok":false,"error":{"code":"conflict","message":"private fixture must not escape"}})
        }
        _ => {
            json!({"ok":false,"error":{"code":"permissionDenied","message":"sensitive binding details"}})
        }
    };
    let bytes = serde_json::to_vec(&response).unwrap().into_boxed_slice();
    *out = bytes.len();
    Box::into_raw(bytes) as *mut u8
}
unsafe extern "C" fn free(ptr: *mut u8, len: usize) {
    drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)));
}
fn binding(version: u32, token: &mut [u8]) -> Result<HostData, String> {
    unsafe {
        HostData::from_api(&NativeDataApi {
            version,
            invoke: Some(invoke),
            free: Some(free),
            token: token.as_ptr(),
            token_len: token.len(),
        })
    }
}
#[test]
fn uses_owned_token_and_requires_real_attachment_capability() {
    let mut source = b"session-token".to_vec();
    let client = binding(1, &mut source).unwrap();
    source.fill(b'X');
    client.require_history().unwrap();
    assert_eq!(
        client
            .call(json!({"method":"get","type":"clipboard.history.v1","id":"one"}))
            .unwrap(),
        Value::Null
    );
    assert_eq!(
        client.call(json!({"method":"put"})).unwrap_err(),
        "conflict"
    );
}
#[test]
fn missing_binding_or_incompatible_host_does_not_start_history() {
    assert!(unsafe { HostData::from_api(std::ptr::null()) }.is_err());
    assert!(binding(2, &mut b"session-token".to_vec()).is_err());
    let client = binding(1, &mut b"unbound-old-host".to_vec()).unwrap();
    assert_eq!(client.require_history().unwrap_err(), "hostDataUnsupported");
}
