use super::*;
use crate::{
    content::decode_png,
    protocol::{ListParams, MAX_PNG_BYTES},
};
use image::{codecs::png::PngEncoder, DynamicImage, ImageEncoder};
use records::{in_window, order, validate_record_id, window};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct IdParams {
    id: String,
    pinned: Option<bool>,
    #[serde(default)]
    thumbnail: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ClearParams {
    #[serde(default)]
    include_pinned: bool,
    from: Option<u64>,
    until: Option<u64>,
}

impl History {
    pub fn command(&mut self, method: &str, payload: Value, now: u64) -> Result<Value> {
        match method {
            "clipboard_list" => self.list(payload),
            "clipboard_get"
            | "clipboard_get_image"
            | "clipboard_set_pinned"
            | "clipboard_delete" => {
                let request: IdParams =
                    serde_json::from_value(payload).map_err(|_| "invalidPayload")?;
                validate_record_id(&request.id)?;
                let found = self.get_row(HISTORY, &request.id)?;
                let Some(mut row) = found else {
                    return if method == "clipboard_delete" {
                        Ok(json!({"removed":0}))
                    } else {
                        Err("notFound".into())
                    };
                };
                let Some(mut item) = row.item(true)? else {
                    return if method == "clipboard_delete" {
                        Ok(json!({"removed":0}))
                    } else {
                        Err("notFound".into())
                    };
                };
                match method {
                    "clipboard_get" => {
                        let mut result = json!(item);
                        if let Some(text) = row.data.get("text") {
                            result["text"] = text.clone();
                        }
                        Ok(result)
                    }
                    "clipboard_get_image" => self.image(&row, &item, request.thumbnail),
                    "clipboard_set_pinned" => {
                        let pinned = request.pinned.ok_or("invalidPayload")?;
                        if pinned != item.pinned {
                            item.pinned = pinned;
                            row.data["item"] = json!(item);
                            self.put(HISTORY, &row.id, row.revision, row.data, row.private_data)?;
                            self.maintain(now)?;
                        }
                        Ok(json!({"removed":0}))
                    }
                    _ => {
                        self.remove(&row)?;
                        Ok(json!({"removed":1}))
                    }
                }
            }
            "clipboard_clear" => {
                let request: ClearParams =
                    serde_json::from_value(payload).map_err(|_| "invalidPayload")?;
                let window = window(request.from, request.until)?;
                let rows = self.visit(false, |mut row| {
                    if row.item(false)?.is_some_and(|item| {
                        (request.include_pinned || !item.pinned) && in_window(&item, window)
                    }) {
                        row.data = Value::Null;
                        return Ok(Some(row));
                    }
                    Ok(None)
                })?;
                for row in &rows {
                    self.remove(row)?;
                }
                Ok(json!({"removed":rows.len()}))
            }
            "clipboard_get_settings" => Ok(json!(self.settings)),
            "clipboard_update_settings" => {
                let next = self.settings.updated(payload)?;
                let row = self.put(
                    LOCAL,
                    SETTINGS,
                    self.settings_revision,
                    json!(next),
                    Value::Null,
                )?;
                self.settings_revision = row.revision;
                self.settings = next;
                // Retention is a separate operation from the settings CAS. Do not
                // tell the pause coordinator the setting failed after it committed.
                Ok(json!(self.settings))
            }
            _ => Err("unknownMethod".into()),
        }
    }

    fn list(&self, payload: Value) -> Result<Value> {
        let request: ListParams = serde_json::from_value(payload).map_err(|_| "invalidPayload")?;
        let kind = request.kind.as_deref().unwrap_or("all");
        if !matches!(kind, "all" | "text" | "image") {
            return Err("invalidFilter".into());
        }
        let query = request.query.unwrap_or_default();
        if query.len() > 4096 {
            return Err("queryTooLarge".into());
        }
        let query = query.to_ascii_lowercase();
        let window = window(request.from, request.until)?;
        let full_body = !query.is_empty();
        let mut matches = self.visit(full_body, |row| {
            Ok(row.item(full_body)?.filter(|item| {
                (kind == "all" || kind == item.kind)
                    && (!request.pinned_only.unwrap_or(false) || item.pinned)
                    && (query.is_empty()
                        || row.data["text"]
                            .as_str()
                            .is_some_and(|text| text.to_ascii_lowercase().contains(&query)))
                    && in_window(item, window)
            }))
        })?;
        matches.sort_by(order);
        let total = matches.len();
        let offset = request.offset.unwrap_or(0).min(MAX_NUMBER);
        let limit = request.limit.unwrap_or(50).clamp(1, 100);
        let items: Vec<_> = matches
            .into_iter()
            .skip(usize::try_from(offset).unwrap_or(usize::MAX))
            .take(limit as usize)
            .collect();
        Ok(json!({"items":items,"total":total,"offset":offset,"limit":limit}))
    }

    fn image(&self, row: &Row, item: &HistoryItem, thumbnail: bool) -> Result<Value> {
        if item.kind != "image" {
            return Err("notImage".into());
        }
        let attachment = &row.data["attachment"];
        let id = validate_attachment(attachment, item.byte_size)?;
        let payload = self
            .host
            .call(json!({"method":"attachmentRead","type":HISTORY,"id":id}))?;
        if payload["reference"] != *attachment {
            return Err("invalidHistoryRecord".into());
        }
        let encoded = payload["dataBase64"]
            .as_str()
            .filter(|v| v.len() <= MAX_PNG_BYTES.div_ceil(3) * 4)
            .ok_or("invalidImage")?;
        let bytes = STANDARD.decode(encoded).map_err(|_| "invalidImage")?;
        if attachment["sha256"] != format!("{:x}", Sha256::digest(&bytes)) {
            return Err("hashMismatch".into());
        }
        let decoded = decode_png(&bytes)?;
        verify_image(item, &bytes, &decoded)?;
        if !thumbnail {
            return Ok(
                json!({"dataUrl":format!("data:image/png;base64,{encoded}"),"width":decoded.width(),"height":decoded.height()}),
            );
        }
        let small = decoded.thumbnail(256, 256).to_rgba8();
        let mut png = Vec::new();
        PngEncoder::new(&mut png)
            .write_image(
                small.as_raw(),
                small.width(),
                small.height(),
                image::ExtendedColorType::Rgba8,
            )
            .map_err(|_| "imageEncodingError")?;
        Ok(
            json!({"dataUrl":format!("data:image/png;base64,{}",STANDARD.encode(png)),"width":small.width(),"height":small.height()}),
        )
    }
}

pub(super) fn verify_image(item: &HistoryItem, bytes: &[u8], image: &DynamicImage) -> Result<()> {
    if bytes.len() as u64 != item.byte_size
        || Some(image.width()) != item.width
        || Some(image.height()) != item.height
    {
        return Err("imageDimensionsMismatch".into());
    }
    let rgba = image.to_rgba8();
    let mut hash = Sha256::new();
    hash.update(b"otools:clipboard:image:v1\0");
    hash.update(u64::from(image.width()).to_le_bytes());
    hash.update(u64::from(image.height()).to_le_bytes());
    hash.update(rgba.as_raw());
    if item.hash != format!("{:x}", hash.finalize()) {
        return Err("hashMismatch".into());
    }
    Ok(())
}
