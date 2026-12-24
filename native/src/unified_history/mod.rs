//! Broker-backed history, used by the native worker without a WebView.
mod commands;
mod migration;
mod records;

use crate::{
    content::normalize,
    host_data::HostData,
    protocol::{HistoryItem, Result, Settings},
};
use base64::{engine::general_purpose::STANDARD, Engine};
use records::{text_record, validate_attachment, Row, MAX_NUMBER};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    path::Path,
    sync::atomic::{AtomicUsize, Ordering},
};
use uuid::Uuid;

const HISTORY: &str = "clipboard.history.v1";
const LOCAL: &str = "clipboard.local.v1";
const SETTINGS: &str = "settings";
const LEGACY: &str = "legacy-v1";
const DAY_MS: u64 = 86_400_000;

pub struct History {
    host: HostData,
    settings: Settings,
    settings_revision: u64,
    observed: Option<String>,
    import_warning: bool,
    /// Negotiated host list page cap. Hosts that only allow 20 rows/page reject
    /// larger pages with invalidRequest; we fall back to 20 once and remember it.
    page_cap: AtomicUsize,
}

#[derive(Deserialize)]
struct Page {
    items: Vec<Value>,
    next: Option<String>,
    after: String,
}

impl History {
    pub fn open(host: HostData, root: &Path) -> Result<Self> {
        Self::open_cancellable(host, root, || false)
    }

    pub(crate) fn open_cancellable(
        host: HostData,
        root: &Path,
        stopping: impl Fn() -> bool,
    ) -> Result<Self> {
        host.require_history()?;
        let mut this = Self {
            host,
            settings: Settings::default(),
            settings_revision: 0,
            observed: None,
            import_warning: false,
            page_cap: AtomicUsize::new(200),
        };
        this.migrate(root, stopping)?;
        let row = this
            .get_row(LOCAL, SETTINGS)?
            .filter(|r| !r.deleted)
            .ok_or("invalidSettings")?;
        this.settings = serde_json::from_value(row.data).map_err(|_| "invalidSettings")?;
        this.settings.updated(json!({}))?;
        this.settings_revision = row.revision;
        // Only the local worker creates this marker. Preserve migration
        // placeholders and copies that came from another device.
        let abandoned = this.visit(false, |mut row| {
            if row.deleted
                || row.data != json!({"pending": true})
                || row.private_data["capturePending"] != true
            {
                return Ok(None);
            }
            row.data = Value::Null;
            Ok(Some(row))
        })?;
        for row in abandoned {
            this.remove(&row)?;
        }
        Ok(this)
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }
    pub fn import_warning(&self) -> bool {
        self.import_warning
    }

    fn get_row(&self, kind: &str, id: &str) -> Result<Option<Row>> {
        let value = self
            .host
            .call(json!({"method":"get","type":kind,"id":id}))?;
        if value.is_null() {
            Ok(None)
        } else {
            Row::decode(value, Some(id)).map(Some)
        }
    }

    fn put(&self, kind: &str, id: &str, revision: u64, data: Value, private: Value) -> Result<Row> {
        let mut request =
            json!({"method":"put","type":kind,"id":id,"expectedRevision":revision,"data":data});
        if !private.is_null() {
            request["privateData"] = private;
        }
        let row = Row::decode(self.host.call(request)?, Some(id))?;
        if row.deleted || row.revision <= revision {
            return Err("invalidHistoryRecord".into());
        }
        Ok(row)
    }

    fn remove(&self, row: &Row) -> Result<()> {
        self.host.call(
            json!({"method":"remove","type":HISTORY,"id":row.id,"expectedRevision":row.revision}),
        )?;
        Ok(())
    }

    fn page(&self, cursor: Option<&str>, limit: usize, full_body: bool) -> Result<Page> {
        let cap = self.page_cap.load(Ordering::Relaxed);
        let limit = limit.min(cap);
        let mut request = json!({"method":"list","type":HISTORY,"limit":limit});
        if !full_body {
            request["omitDataFields"] = json!(["text"]);
        }
        if let Some(cursor) = cursor {
            request["cursor"] = json!(cursor);
        }
        let reply = match self.host.call(request.clone()) {
            Ok(reply) => reply,
            Err(error) if error == "invalidRequest" && cap > 20 => {
                self.page_cap.store(20, Ordering::Relaxed);
                request["limit"] = json!(20);
                self.host.call(request)?
            }
            Err(error) => return Err(error),
        };
        serde_json::from_value(reply).map_err(|_| "invalidHistoryRecord".into())
    }

    fn visit<T>(
        &self,
        full_body: bool,
        mut select: impl FnMut(Row) -> Result<Option<T>>,
    ) -> Result<Vec<T>> {
        for _ in 0..3 {
            let result = (|| {
                let mut output = Vec::new();
                let mut cursor = None::<String>;
                let mut seen = HashSet::new();
                // Host native data API allows up to 200 rows/page. Omitting text
                // keeps each 200-row page small, so cut round-trips ~10x; full
                // body pages carry text and stay at 20 to bound response size.
                let page_size = if full_body { 20 } else { 200 };
                loop {
                    let page = self.page(cursor.as_deref(), page_size, full_body)?;
                    for value in page.items {
                        if let Some(item) = select(Row::decode(value, None)?)? {
                            output.push(item);
                        }
                    }
                    let Some(next) = page.next else {
                        return Ok(output);
                    };
                    if !seen.insert(next.clone()) {
                        return Err("invalidHistoryRecord".into());
                    }
                    cursor = Some(next);
                }
            })();
            match result {
                Err(ref error) if error == "resyncRequired" => continue,
                _ => return result,
            }
        }
        Err("resyncRequired".into())
    }

    // The first-page checkpoint changes with every stream edit (including replay).
    // A poll invalidates listeners; it never uses history to write the OS clipboard.
    pub fn poll_changed(&mut self) -> Result<bool> {
        let token = self.page(None, 1, false)?.after;
        Ok(self
            .observed
            .replace(token.clone())
            .is_some_and(|old| old != token))
    }

    pub fn stats(&self) -> Result<(u64, u64)> {
        let sizes = self.visit(false, |row| Ok(row.item(false)?.map(|item| item.byte_size)))?;
        Ok((
            sizes.len() as u64,
            sizes.into_iter().fold(0u64, u64::saturating_add),
        ))
    }

    fn save_image(&self, parent: Row, item: &HistoryItem, bytes: &[u8]) -> Result<()> {
        let reference=self.host.call(json!({"method":"attachmentImportImage","type":HISTORY,"recordId":item.id,"name":"clipboard.png","mimeType":"image/png","reuseIdentical":true,"dataBase64":STANDARD.encode(bytes)}))?;
        validate_attachment(&reference, item.byte_size)?;
        if reference["sha256"] != format!("{:x}", Sha256::digest(bytes)) {
            return Err("hashMismatch".into());
        }
        self.put(
            HISTORY,
            &item.id,
            parent.revision,
            json!({"item":item,"attachment":reference}),
            json!({"originatedHere":true}),
        )?;
        Ok(())
    }

    pub fn capture(&mut self, payload: Value, now: u64) -> Result<bool> {
        if self.settings.paused {
            return Ok(false);
        }
        let captures = normalize(payload)?;
        let keys: HashSet<_> = captures.iter().map(|c| (c.kind, c.hash.as_str())).collect();
        let mut candidates = self.visit(false, |row| {
            if let Some(item) = row.item(false)? {
                if keys.contains(&(item.kind.as_str(), item.hash.as_str())) {
                    return Ok(Some((item, row)));
                }
            }
            Ok(None)
        })?;
        candidates.sort_by(|(a, _), (b, _)| records::order(a, b));
        // Preflight both representations before any write: never silently trim text.
        let mut prepared = Vec::new();
        let mut new_bytes = 0u64;
        for capture in captures {
            let existing = candidates
                .iter()
                .position(|(item, _)| item.hash == capture.hash && item.kind == capture.kind);
            let (item, data, previous) = if let Some(i) = existing {
                let (mut item, mut row) = candidates.remove(i);
                item.copy_count = (item.copy_count + 1).min(MAX_NUMBER);
                item.last_copied_at = item.last_copied_at.max(now.min(MAX_NUMBER));
                row.data["item"] = json!(item);
                if let Some(text) = &capture.text {
                    row.data = text_record(&item, text)?;
                }
                (item, std::mem::take(&mut row.data), Some(row))
            } else {
                let now = now.min(MAX_NUMBER);
                let item = HistoryItem {
                    id: Uuid::new_v4().to_string(),
                    kind: capture.kind.into(),
                    hash: capture.hash,
                    preview: capture.preview,
                    byte_size: capture.byte_size,
                    width: capture.width,
                    height: capture.height,
                    created_at: now,
                    last_copied_at: now,
                    copy_count: 1,
                    pinned: false,
                };
                let data = if let Some(text) = &capture.text {
                    text_record(&item, text)?
                } else {
                    Value::Null
                };
                new_bytes = new_bytes.saturating_add(item.byte_size);
                (item, data, None)
            };
            prepared.push((item, data, previous, capture.png));
        }
        if new_bytes > 0 {
            let pinned = self.visit(false, |row| {
                Ok(row
                    .item(false)?
                    .filter(|item| row.local() && item.pinned)
                    .map(|item| item.byte_size))
            })?;
            if pinned.into_iter().fold(new_bytes, u64::saturating_add) > self.settings.max_bytes {
                return Err("storageFull".into());
            }
        }
        let changed = !prepared.is_empty();
        for (item, data, previous, png) in prepared {
            if let Some(row) = previous {
                self.put(HISTORY, &item.id, row.revision, data, row.private_data)?;
            } else if let Some(bytes) = png {
                let parent = self.put(
                    HISTORY,
                    &item.id,
                    0,
                    json!({"pending":true}),
                    json!({"capturePending":true}),
                )?;
                if let Err(error) = self.save_image(parent, &item, &bytes) {
                    // Do not tombstone a parent that may already have been finalized.
                    if let Ok(Some(row)) = self.get_row(HISTORY, &item.id) {
                        if row.data == json!({"pending":true})
                            && row.private_data["capturePending"] == true
                        {
                            let _ = self.remove(&row);
                        }
                    }
                    return Err(error);
                }
            } else {
                self.put(HISTORY, &item.id, 0, data, json!({"originatedHere":true}))?;
            }
        }
        Ok(self.maintain(now)? || changed)
    }

    pub fn maintain(&mut self, now: u64) -> Result<bool> {
        let cutoff = now.saturating_sub(self.settings.retention_days.saturating_mul(DAY_MS));
        let mut items = self.visit(false, |mut row| {
            let item = row.item(false)?.filter(|_| row.local());
            // Retention needs only metadata and CAS revisions, not bodies.
            row.data = Value::Null;
            Ok(item.map(|item| (item, row)))
        })?;
        items.sort_by(|(a, _), (b, _)| records::order(a, b));
        let mut bytes = 0u64;
        let mut count = 0u64;
        let mut changed = false;
        for (item, row) in items {
            if !item.pinned
                && (item.last_copied_at < cutoff
                    || count >= self.settings.max_entries
                    || bytes.saturating_add(item.byte_size) > self.settings.max_bytes)
            {
                self.remove(&row)?;
                changed = true;
            } else {
                bytes = bytes.saturating_add(item.byte_size);
                if !item.pinned {
                    count += 1;
                }
            }
        }
        Ok(changed)
    }
}
