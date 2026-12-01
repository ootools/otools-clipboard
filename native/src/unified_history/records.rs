use crate::protocol::{
    valid_hash, validate_id, HistoryItem, Result, MAX_PNG_BYTES, MAX_TEXT_BYTES, PREVIEW_CHARS,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::cmp::Ordering;

pub(super) const MAX_NUMBER: u64 = 9_007_199_254_740_991;
// Broker limits count the complete serialized resource (owner, CAS metadata, etc.).
const MAX_HISTORY_DATA: usize = 1024 * 1024 - 4096;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Row {
    pub id: String,
    pub revision: u64,
    pub deleted: bool,
    pub data: Value,
    #[serde(default)]
    pub private_data: Value,
}
impl Row {
    pub fn decode(value: Value, id: Option<&str>) -> Result<Self> {
        let row: Self = serde_json::from_value(value).map_err(|_| "invalidHistoryRecord")?;
        if row.id.is_empty()
            || id.is_some_and(|id| row.id != id)
            || !(1..=MAX_NUMBER).contains(&row.revision)
        {
            return Err("invalidHistoryRecord".into());
        }
        Ok(row)
    }
    pub fn item(&self, full_body: bool) -> Result<Option<HistoryItem>> {
        if self.deleted || self.data == json!({"pending":true}) {
            return Ok(None);
        }
        let mut item: HistoryItem = serde_json::from_value(self.data["item"].clone())
            .map_err(|_| "invalidHistoryRecord")?;
        // Conflict restore changes the authoritative record ID, not the payload.
        item.id.clone_from(&self.id);
        validate_item(&item)?;
        match item.kind.as_str() {
            "text" => {
                if full_body {
                    let text = self.data["text"]
                        .as_str()
                        .filter(|v| v.len() as u64 == item.byte_size)
                        .ok_or("invalidHistoryRecord")?;
                    item.preview = text.chars().take(PREVIEW_CHARS).collect();
                } else {
                    item.preview = item.preview.chars().take(PREVIEW_CHARS).collect();
                }
            }
            "image" => {
                validate_attachment(&self.data["attachment"], item.byte_size)?;
                item.preview = format!("{} × {}", item.width.unwrap(), item.height.unwrap());
            }
            _ => return Err("invalidHistoryRecord".into()),
        }
        Ok(Some(item))
    }
    pub fn local(&self) -> bool {
        self.private_data["originatedHere"] == true
    }
}
pub(super) fn validate_record_id(id: &str) -> Result<()> {
    validate_id(id.strip_prefix("restored-").unwrap_or(id))
}

pub(super) fn validate_item(item: &HistoryItem) -> Result<()> {
    validate_record_id(&item.id)?;
    if !valid_hash(&item.hash)
        || !(1..=MAX_NUMBER).contains(&item.copy_count)
        || item.created_at > item.last_copied_at
        || item.last_copied_at > MAX_NUMBER
    {
        return Err("invalidHistoryRecord".into());
    }
    let valid = match (item.kind.as_str(), item.width, item.height) {
        ("text", None, None) => item.byte_size > 0 && item.byte_size <= MAX_TEXT_BYTES as u64,
        ("image", Some(w), Some(h)) => {
            w > 0
                && h > 0
                && w <= crate::protocol::MAX_DIMENSION
                && h <= crate::protocol::MAX_DIMENSION
                && u64::from(w) * u64::from(h) <= crate::protocol::MAX_PIXELS
                && item.byte_size > 0
                && item.byte_size <= MAX_PNG_BYTES as u64
        }
        _ => false,
    };
    if !valid {
        return Err("invalidHistoryRecord".into());
    }
    Ok(())
}
pub(super) fn validate_attachment(value: &Value, size: u64) -> Result<&str> {
    if value["size"] != size
        || value["mimeType"] != "image/png"
        || !value["name"].is_string()
        || !value["sha256"].as_str().is_some_and(valid_hash)
    {
        return Err("invalidHistoryRecord".into());
    }
    let id = value["id"].as_str().ok_or("invalidHistoryRecord")?;
    validate_id(id)?;
    Ok(id)
}
pub(super) fn text_record(item: &HistoryItem, text: &str) -> Result<Value> {
    let data = json!({"item":item,"text":text});
    if serde_json::to_vec(&data)
        .map_err(|_| "serializeError")?
        .len()
        > MAX_HISTORY_DATA
    {
        return Err("historyRecordTooLarge".into());
    }
    Ok(data)
}
pub(super) fn order(a: &HistoryItem, b: &HistoryItem) -> Ordering {
    b.pinned
        .cmp(&a.pinned)
        .then_with(|| b.last_copied_at.cmp(&a.last_copied_at))
        .then_with(|| a.id.cmp(&b.id))
}
pub(super) fn window(from: Option<u64>, until: Option<u64>) -> Result<Option<(u64, u64)>> {
    match (from, until) {
        (None, None) => Ok(None),
        (Some(from), Some(until)) if from <= until && until <= MAX_NUMBER => {
            Ok(Some((from, until)))
        }
        _ => Err("invalidFilter".into()),
    }
}
pub(super) fn in_window(item: &HistoryItem, window: Option<(u64, u64)>) -> bool {
    window.is_none_or(|(from, until)| (from..until).contains(&item.last_copied_at))
}
