use super::*;
use crate::{legacy_history::LegacyHistory, protocol::PREVIEW_CHARS};
use records::validate_item;

impl History {
    pub(super) fn migrate(&mut self, root: &Path, stopping: impl Fn() -> bool) -> Result<()> {
        if stopping() {
            return Err("runtimeStopping".into());
        }
        let receipt = self.get_row(LOCAL, LEGACY)?;
        // Existing/tombstoned receipts prevent resurrection after explicit deletion.
        if let Some(row) = receipt.as_ref().filter(|row| !row.deleted) {
            if row.data["version"] != 1 || row.data["complete"] != true {
                return Err("invalidHistoryRecord".into());
            }
            self.import_warning = row.data["oversizedTextSkipped"]
                .as_u64()
                .ok_or("invalidHistoryRecord")?
                > 0;
        }
        let legacy = if receipt.is_none() {
            LegacyHistory::open(root)?
        } else {
            None
        };
        if self.get_row(LOCAL, SETTINGS)?.is_none() {
            let settings = legacy
                .as_ref()
                .map(|old| old.settings.clone())
                .unwrap_or_default();
            self.create_local(SETTINGS, json!(settings))?;
        }
        if receipt.is_some() {
            return Ok(());
        }
        let mut oversized = 0u64;
        let mut missing_image = false;
        if let Some(legacy) = legacy {
            legacy.visit(|mut item, text| {
                if stopping() {
                    return Err("runtimeStopping".into());
                }
                let id = item.id.clone();
                let current = self.get_row(HISTORY, &id)?;
                let marker = json!({"legacyImageHash":item.hash});
                if current.as_ref().is_some_and(|row| {
                    row.deleted || row.data != json!({"pending":true}) || row.private_data != marker
                }) {
                    return Ok(());
                }
                validate_item(&item)?;
                match item.kind.as_str() {
                    "text" => {
                        if current.is_some() {
                            return Ok(());
                        }
                        let text = text.ok_or("databaseCorrupt")?;
                        let mut digest = Sha256::new();
                        digest.update(b"otools:clipboard:text:v1\0");
                        digest.update(text.as_bytes());
                        if item.byte_size != text.len() as u64
                            || item.hash != format!("{:x}", digest.finalize())
                        {
                            return Err("hashMismatch".into());
                        }
                        item.preview = text.chars().take(PREVIEW_CHARS).collect();
                        match text_record(&item, &text) {
                            Ok(data) => self.create_legacy_text(&id, data),
                            Err(error) if error == "historyRecordTooLarge" => {
                                oversized += 1;
                                Ok(())
                            }
                            Err(error) => Err(error),
                        }
                    }
                    "image" => {
                        let bytes = match legacy.png(&item.hash) {
                            Ok(bytes) => bytes,
                            Err(error) if error == "imageMissing" => {
                                missing_image = true;
                                return Ok(());
                            }
                            Err(error) => return Err(error),
                        };
                        let decoded = crate::content::decode_png(&bytes)?;
                        super::commands::verify_image(&item, &bytes, &decoded)?;
                        item.preview = format!("{} × {}", decoded.width(), decoded.height());
                        let row = match current {
                            Some(row) => row,
                            None => {
                                match self.put(HISTORY, &id, 0, json!({"pending":true}), marker) {
                                    Ok(row) => row,
                                    Err(error) if error == "conflict" => {
                                        // Confirm this ID actually exists; never overwrite a concurrent record.
                                        return self
                                            .get_row(HISTORY, &id)?
                                            .map(|_| ())
                                            .ok_or(error);
                                    }
                                    Err(error) => return Err(error),
                                }
                            }
                        };
                        self.save_image(row, &item, &bytes)
                    }
                    _ => Err("databaseCorrupt".into()),
                }
            })?;
        }
        self.import_warning = missing_image || oversized > 0;
        // Healthy records are already usable. Without a completion receipt the
        // missing file can still be picked up on the next launch after repair.
        if missing_image {
            return Ok(());
        }
        self.create_local(
            LEGACY,
            json!({"version":1,"complete":true,"oversizedTextSkipped":oversized}),
        )?;
        Ok(())
    }

    fn create_legacy_text(&self, id: &str, data: Value) -> Result<()> {
        match self.put(HISTORY, id, 0, data, json!({"originatedHere":true})) {
            Err(error) if error == "conflict" => {
                self.get_row(HISTORY, id)?.map(|_| ()).ok_or(error)
            }
            result => result.map(|_| ()),
        }
    }

    fn create_local(&self, id: &str, data: Value) -> Result<()> {
        match self.put(LOCAL, id, 0, data, Value::Null) {
            Err(error) if error == "conflict" => self
                .get_row(LOCAL, id)?
                .filter(|r| !r.deleted)
                .map(|_| ())
                .ok_or(error),
            result => result.map(|_| ()),
        }
    }
}
