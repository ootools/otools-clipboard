#![allow(dead_code)]
use base64::{engine::general_purpose::STANDARD, Engine};
use otools_clipboard_native::{
    host_data::{HostData, NativeDataApi},
    otools_plugin_bind_data,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashMap},
    sync::{Mutex, OnceLock},
};
pub const KIND: &str = "clipboard.history.v1";
pub const LOCAL: &str = "clipboard.local.v1";

#[derive(Default)]
pub struct Broker {
    rows: BTreeMap<(String, String), Value>,
    images: HashMap<String, Value>,
    pub fail_image: bool,
    pub resync_once: bool,
    sequence: u64,
    pub list_calls: usize,
    pub full_list_calls: usize,
    pub max_list_limit: Option<usize>,
    pub list_limits: Vec<usize>,
}
pub fn brokers() -> &'static Mutex<HashMap<String, Broker>> {
    static STATE: OnceLock<Mutex<HashMap<String, Broker>>> = OnceLock::new();
    STATE.get_or_init(Default::default)
}
fn error(code: &str) -> Value {
    json!({"ok":false,"error":{"code":code}})
}
fn reply(data: Value) -> Value {
    json!({"ok":true,"data":data})
}
impl Broker {
    fn call(&mut self, r: &Value) -> Value {
        let key = (
            r["type"].as_str().unwrap_or("").to_owned(),
            r["id"].as_str().unwrap_or("").to_owned(),
        );
        match r["method"].as_str().unwrap_or("") {
            "capabilities" => reply(
                json!({"version":1,"data":["get","list","put","remove"],"attachments":{"methods":["attachmentImportImage","attachmentRead"],"maxBytes":26214400,"reuseIdentical":true},"maxRequestBytes":41943040,"maxResponseBytes":41943040,"listOmitDataFields":true}),
            ),
            "get" => reply(self.rows.get(&key).cloned().unwrap_or(Value::Null)),
            "list" => {
                self.list_calls += 1;
                let limit = r["limit"].as_u64().unwrap_or(20) as usize;
                self.list_limits.push(limit);
                if self.max_list_limit.is_some_and(|max| limit > max) {
                    return error("invalidRequest");
                }
                let fields = r["omitDataFields"].as_array();
                if fields.is_none_or(Vec::is_empty) {
                    self.full_list_calls += 1;
                }
                let offset = r["cursor"]
                    .as_str()
                    .and_then(|s| s.parse::<usize>().ok())
                    .unwrap_or(0);
                if offset > 0 && self.resync_once {
                    self.resync_once = false;
                    return error("resyncRequired");
                }
                let rows: Vec<_> = self
                    .rows
                    .iter()
                    .filter(|((kind, _), _)| kind == &key.0)
                    .map(|(_, row)| row)
                    .collect();
                let next = if offset + 1 < rows.len() {
                    json!((offset + 1).to_string())
                } else {
                    Value::Null
                };
                reply(
                    json!({"items":rows.into_iter().skip(offset).take(1).map(|row| {
                        let mut row=row.clone();
                        if let (Some(fields),Some(data))=(fields,row["data"].as_object_mut()) {
                            for key in fields.iter().filter_map(Value::as_str) {data.remove(key);}
                        }
                        row
                    }).collect::<Vec<_>>(),"next":next,"after":self.sequence.to_string()}),
                )
            }
            "put" | "remove" => {
                let old = self.rows.get(&key);
                let rev = old.and_then(|v| v["revision"].as_u64()).unwrap_or(0);
                if r["expectedRevision"] != rev {
                    return error("conflict");
                }
                let deleted = r["method"] == "remove";
                if !deleted && old.is_some_and(|v| v["deleted"] == true) {
                    return error("deleted");
                }
                let mut row = json!({"type":key.0,"id":key.1,"revision":rev+1,"deleted":deleted,"data":if deleted {Value::Null} else {r["data"].clone()}});
                if let Some(value) = r.get("privateData") {
                    row["privateData"] = value.clone();
                }
                if key.0 == KIND {
                    self.sequence += 1;
                }
                self.rows.insert(key, row.clone());
                reply(row)
            }
            "attachmentImportImage" => {
                let key = (key.0, r["recordId"].as_str().unwrap_or("").to_owned());
                if self.fail_image {
                    self.fail_image = false;
                    return error("unavailable");
                }
                if !self.rows.get(&key).is_some_and(|v| v["deleted"] == false) {
                    return error("attachmentNotFound");
                }
                let bytes = STANDARD
                    .decode(r["dataBase64"].as_str().unwrap_or(""))
                    .unwrap_or_default();
                let id = uuid::Uuid::new_v4().to_string();
                let reference = json!({"id":id,"name":"clipboard.png","mimeType":"image/png","size":bytes.len(),"sha256":format!("{:x}",Sha256::digest(bytes))});
                self.images.insert(
                    id,
                    json!({"reference":reference,"dataBase64":r["dataBase64"]}),
                );
                reply(reference)
            }
            "attachmentRead" => self
                .images
                .get(&key.1)
                .cloned()
                .map_or_else(|| error("attachmentNotFound"), reply),
            _ => error("invalidRequest"),
        }
    }
}
unsafe extern "C" fn invoke(input: *const u8, len: usize, out: *mut usize) -> *mut u8 {
    // This callback substitutes the host process boundary; product parsing and CAS requests are real.
    let result = std::panic::catch_unwind(|| {
        let e: Value = serde_json::from_slice(std::slice::from_raw_parts(input, len)).unwrap();
        brokers()
            .lock()
            .unwrap()
            .get_mut(e["token"].as_str().unwrap())
            .unwrap()
            .call(&e["request"])
    })
    .unwrap_or_else(|_| error("unavailable"));
    let bytes = serde_json::to_vec(&result).unwrap().into_boxed_slice();
    *out = bytes.len();
    Box::into_raw(bytes) as *mut u8
}
unsafe extern "C" fn free(ptr: *mut u8, len: usize) {
    drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)));
}
pub fn host() -> (String, HostData) {
    let token = uuid::Uuid::new_v4().to_string();
    brokers()
        .lock()
        .unwrap()
        .insert(token.clone(), Broker::default());
    let client = unsafe {
        HostData::from_api(&NativeDataApi {
            version: 1,
            invoke: Some(invoke),
            free: Some(free),
            token: token.as_ptr(),
            token_len: token.len(),
        })
        .unwrap()
    };
    (token, client)
}

#[allow(dead_code)]
pub fn bind(token: &str) {
    unsafe {
        otools_plugin_bind_data(&NativeDataApi {
            version: 1,
            invoke: Some(invoke),
            free: Some(free),
            token: token.as_ptr(),
            token_len: token.len(),
        });
    }
}
