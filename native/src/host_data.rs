//! Self-contained client for the host's documented NativeDataApi v1 callback.
use crate::protocol::Result;
use serde_json::{json, Value};

const MAX_ENVELOPE: usize = 40 * 1024 * 1024;
type Invoke = unsafe extern "C" fn(*const u8, usize, *mut usize) -> *mut u8;
type Free = unsafe extern "C" fn(*mut u8, usize);

#[repr(C)]
pub struct NativeDataApi {
    pub version: u32,
    pub invoke: Option<Invoke>,
    pub free: Option<Free>,
    pub token: *const u8,
    pub token_len: usize,
}

#[derive(Clone)]
pub struct HostData {
    invoke: Invoke,
    free: Free,
    token: String,
}

impl HostData {
    /// # Safety
    /// The API pointer and token must be readable during this call; the host's
    /// function pointers must remain callable for the lifetime of the binding.
    pub unsafe fn from_api(api: *const NativeDataApi) -> Result<Self> {
        let api = api.as_ref().ok_or("hostDataUnsupported")?;
        if api.version != 1 || api.token.is_null() || !(1..=256).contains(&api.token_len) {
            return Err("hostDataUnsupported".into());
        }
        let token = std::str::from_utf8(std::slice::from_raw_parts(api.token, api.token_len))
            .map_err(|_| "hostDataUnsupported")?
            .to_owned();
        Ok(Self {
            invoke: api.invoke.ok_or("hostDataUnsupported")?,
            free: api.free.ok_or("hostDataUnsupported")?,
            token,
        })
    }

    pub fn call(&self, request: Value) -> Result<Value> {
        let encoded = serde_json::to_vec(&json!({"token":self.token,"request":request}))
            .map_err(|_| "invalidRequest")?;
        if encoded.len() > MAX_ENVELOPE {
            return Err("requestTooLarge".into());
        }
        let mut len = 0;
        let ptr = unsafe { (self.invoke)(encoded.as_ptr(), encoded.len(), &mut len) };
        if ptr.is_null() {
            return Err("hostDataUnavailable".into());
        }
        let parsed = if (1..=MAX_ENVELOPE).contains(&len) {
            unsafe { serde_json::from_slice::<Value>(std::slice::from_raw_parts(ptr, len)).ok() }
        } else {
            None
        };
        unsafe { (self.free)(ptr, len) };
        let mut response = parsed.ok_or("hostDataUnavailable")?;
        if response["ok"].as_bool() == Some(true) {
            return response
                .as_object_mut()
                .and_then(|reply| reply.remove("data"))
                .ok_or_else(|| "hostDataUnavailable".into());
        }
        if response["ok"].as_bool() != Some(false) {
            return Err("hostDataUnavailable".into());
        }
        // Never forward host messages or arbitrary codes that can include content.
        Err(match response["error"]["code"].as_str() {
            Some("conflict") => "conflict",
            Some("deleted") => "deleted",
            Some("resyncRequired") => "resyncRequired",
            Some("permissionDenied") => "permissionDenied",
            Some("invalidRequest") => "invalidRequest",
            Some("storageBusy") => "storageBusy",
            Some("attachmentNotFound") => "attachmentNotFound",
            _ => "hostDataUnavailable",
        }
        .into())
    }

    pub fn require_history(&self) -> Result<()> {
        let value = self
            .call(json!({"method":"capabilities"}))
            .map_err(|error| {
                if error == "invalidRequest" {
                    "hostDataUnsupported".into()
                } else {
                    error
                }
            })?;
        let supports = |key: &Value, wanted: &[&str]| {
            key.as_array().is_some_and(|methods| {
                wanted
                    .iter()
                    .all(|method| methods.iter().any(|m| m.as_str() == Some(*method)))
            })
        };
        if value["version"] == 1
            && value["listOmitDataFields"] == true
            && value["attachments"]["reuseIdentical"] == true
            && supports(&value["data"], &["get", "list", "put", "remove"])
            && supports(
                &value["attachments"]["methods"],
                &["attachmentImportImage", "attachmentRead"],
            )
            && value["attachments"]["maxBytes"]
                .as_u64()
                .is_some_and(|v| v >= crate::protocol::MAX_PNG_BYTES as u64)
            && ["maxRequestBytes", "maxResponseBytes"].iter().all(|key| {
                value[key].as_u64().is_some_and(|v| {
                    v >= (crate::protocol::MAX_PNG_BYTES.div_ceil(3) * 4 + 4096) as u64
                })
            })
        {
            Ok(())
        } else {
            Err("hostDataUnsupported".into())
        }
    }
}
