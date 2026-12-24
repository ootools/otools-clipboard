mod support;
use base64::{engine::general_purpose::STANDARD, Engine};
use image::{codecs::png::PngEncoder, ImageEncoder};
use otools_clipboard_native::{store::Store, unified_history::History};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;
use support::{brokers, host, KIND, LOCAL};
use tempfile::TempDir;
const NOW: u64 = 2_000_000_000_000;
fn text(text: &str) -> Value {
    let mut hash = Sha256::new();
    hash.update(b"otools:clipboard:text:v1\0");
    hash.update(text.as_bytes());
    json!({"text":{"text":text,"hash":format!("{:x}",hash.finalize())}})
}
fn image() -> Value {
    let rgba = [255, 2, 8, 255];
    let mut bytes = vec![];
    PngEncoder::new(&mut bytes)
        .write_image(&rgba, 1, 1, image::ExtendedColorType::Rgba8)
        .unwrap();
    let mut hash = Sha256::new();
    hash.update(b"otools:clipboard:image:v1\0");
    hash.update(1u64.to_le_bytes());
    hash.update(1u64.to_le_bytes());
    hash.update(rgba);
    json!({"image":{"pngBase64":STANDARD.encode(bytes),"width":1,"height":1,"hash":format!("{:x}",hash.finalize())}})
}
#[test]
fn interrupted_image_import_resumes_without_overwriting_existing_records_or_legacy_bytes() {
    let root = TempDir::new().unwrap();
    let mut legacy = Store::open(root.path(), NOW).unwrap();
    legacy.capture(text("legacy retained"), NOW).unwrap();
    legacy.capture(text("already removed"), NOW + 1).unwrap();
    let fixture_image = image();
    legacy.capture(fixture_image.clone(), NOW + 2).unwrap();
    let items = legacy.command("clipboard_list", json!({}), NOW).unwrap();
    let find = |preview: &str| {
        items["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["preview"] == preview)
            .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let removed = find("already removed");
    let retained = find("legacy retained");
    let picture = find("1 × 1");
    legacy
        .command(
            "clipboard_set_pinned",
            json!({"id":picture,"pinned":true}),
            NOW,
        )
        .unwrap();
    legacy
        .command(
            "clipboard_update_settings",
            json!({"paused":true,"maxEntries":17}),
            NOW,
        )
        .unwrap();
    legacy.flush().unwrap();
    drop(legacy);
    let db = root.path().join("clipboard/history.sqlite3");
    let before = fs::read(&db).unwrap();
    let png = root.path().join("clipboard/images").join(format!(
        "{}.png",
        fixture_image["image"]["hash"].as_str().unwrap()
    ));
    let image_before = fs::read(&png).unwrap();
    let (token, client) = host();
    client
        .call(json!({"method":"remove","type":KIND,"id":removed,"expectedRevision":0}))
        .unwrap();
    brokers()
        .lock()
        .unwrap()
        .get_mut(&token)
        .unwrap()
        .fail_image = true;
    assert_eq!(
        History::open(client.clone(), root.path()).err().as_deref(),
        Some("hostDataUnavailable")
    );
    let pending = client
        .call(json!({"method":"get","type":KIND,"id":picture}))
        .unwrap();
    assert_eq!(pending["data"], json!({"pending":true}));
    assert_eq!(
        client
            .call(json!({"method":"get","type":LOCAL,"id":"legacy-v1"}))
            .unwrap(),
        Value::Null
    );
    let mut history = History::open(client.clone(), root.path()).unwrap();
    let page = history.command("clipboard_list", json!({}), NOW).unwrap();
    assert_eq!(page["total"], 2);
    assert_eq!(page["items"][0]["id"], picture);
    assert_eq!(page["items"][0]["pinned"], true);
    assert_eq!(
        history
            .command("clipboard_get", json!({"id":retained}), NOW)
            .unwrap()["text"],
        "legacy retained"
    );
    assert_eq!(
        history
            .command("clipboard_get_image", json!({"id":picture}), NOW)
            .unwrap()["dataUrl"]
            .as_str()
            .unwrap(),
        format!(
            "data:image/png;base64,{}",
            fixture_image["image"]["pngBase64"].as_str().unwrap()
        )
    );
    assert!(history.settings().paused);
    assert_eq!(history.settings().max_entries, 17);
    assert_eq!(fs::read(db).unwrap(), before);
    assert_eq!(fs::read(png).unwrap(), image_before);
    assert_eq!(
        client
            .call(json!({"method":"get","type":KIND,"id":removed}))
            .unwrap()["revision"],
        1
    );
    let revision = client
        .call(json!({"method":"get","type":KIND,"id":picture}))
        .unwrap()["revision"]
        .clone();
    History::open(client.clone(), root.path()).unwrap();
    assert_eq!(
        client
            .call(json!({"method":"get","type":KIND,"id":picture}))
            .unwrap()["revision"],
        revision
    );
}
#[test]
fn fresh_history_captures_and_uses_broker_without_creating_a_plugin_database() {
    let root = TempDir::new().unwrap();
    let (token, client) = host();
    let mut history = History::open(client.clone(), root.path()).unwrap();
    assert!(history.capture(text("literal searchable A"), NOW).unwrap());
    assert!(history
        .capture(text("literal searchable A"), NOW + 1)
        .unwrap());
    assert!(history.capture(image(), NOW + 1).unwrap());
    brokers()
        .lock()
        .unwrap()
        .get_mut(&token)
        .unwrap()
        .resync_once = true;
    let list = history
        .command("clipboard_list", json!({"query":"SEARCHABLE"}), NOW)
        .unwrap();
    assert_eq!(list["total"], 1);
    assert_eq!(list["items"][0]["copyCount"], 2);
    assert!(list["items"][0].get("text").is_none());
    let id = list["items"][0]["id"].clone();
    history
        .command("clipboard_set_pinned", json!({"id":id,"pinned":true}), NOW)
        .unwrap();
    assert_eq!(
        history.command("clipboard_clear", json!({}), NOW).unwrap()["removed"],
        1
    );
    assert_eq!(
        history
            .command("clipboard_delete", json!({"id":id}), NOW)
            .unwrap()["removed"],
        1
    );
    assert_eq!(
        client
            .call(json!({"method":"get","type":KIND,"id":id}))
            .unwrap()["deleted"],
        true
    );
    assert!(!root.path().join("clipboard").exists());
}

#[test]
fn automatic_retention_does_not_delete_received_history_but_explicit_delete_can() {
    let root = TempDir::new().unwrap();
    let (_, client) = host();
    let mut history = History::open(client.clone(), root.path()).unwrap();
    assert!(!history.poll_changed().unwrap());
    let remote = "a0000000-0000-4000-8000-000000000001";
    let remote_text = text("remote example");
    client.call(json!({"method":"put","type":KIND,"id":remote,"expectedRevision":0,"data":{"item":{"id":remote,"kind":"text","hash":remote_text["text"]["hash"],"preview":"remote example","byteSize":14,"createdAt":1,"lastCopiedAt":1,"copyCount":1,"pinned":false},"text":"remote example"}})).unwrap();
    assert!(
        history.poll_changed().unwrap(),
        "an incoming record must invalidate the native view"
    );
    assert!(!history.poll_changed().unwrap());
    assert!(history.capture(text("local example"), NOW).unwrap());
    history.maintain(NOW + 45 * 86_400_000).unwrap();
    let list = history.command("clipboard_list", json!({}), NOW).unwrap();
    assert_eq!(list["total"], 1);
    assert_eq!(list["items"][0]["id"], remote);
    assert_eq!(
        history
            .command("clipboard_delete", json!({"id":remote}), NOW)
            .unwrap()["removed"],
        1
    );
    assert_eq!(
        client
            .call(json!({"method":"get","type":KIND,"id":remote}))
            .unwrap()["deleted"],
        true
    );
}

#[test]
fn encoded_oversize_legacy_text_is_reported_without_destroying_source_or_blocking_other_rows() {
    let root = TempDir::new().unwrap();
    let mut old = Store::open(root.path(), NOW).unwrap();
    old.capture(text(&"\0".repeat(200_000)), NOW).unwrap();
    old.capture(text("fits in history"), NOW).unwrap();
    old.flush().unwrap();
    drop(old);
    let db = root.path().join("clipboard/history.sqlite3");
    let before = fs::read(&db).unwrap();
    let (_, client) = host();
    let mut history = History::open(client.clone(), root.path()).unwrap();
    assert!(history.import_warning());
    assert_eq!(
        history.command("clipboard_list", json!({}), NOW).unwrap()["total"],
        1
    );
    assert_eq!(fs::read(db).unwrap(), before);
    assert!(History::open(client, root.path()).unwrap().import_warning());
}

#[test]
fn host_restored_copy_uses_the_new_broker_id_for_list_read_and_mutation() {
    let root = TempDir::new().unwrap();
    let (_, client) = host();
    let mut history = History::open(client.clone(), root.path()).unwrap();
    history.capture(text("original fixture"), NOW).unwrap();
    let page = history.command("clipboard_list", json!({}), NOW).unwrap();
    let original = page["items"][0]["id"].as_str().unwrap();
    let restored = "restored-a0000000-0000-4000-8000-000000000001";
    let record = client
        .call(json!({"method":"get","type":KIND,"id":original}))
        .unwrap();
    client.call(json!({"method":"put","type":KIND,"id":restored,"expectedRevision":0,"data":record["data"]})).unwrap();
    assert_eq!(
        history.command("clipboard_list", json!({}), NOW).unwrap()["total"],
        2
    );
    let detail = history
        .command("clipboard_get", json!({"id":restored}), NOW)
        .unwrap();
    assert_eq!(detail["id"], restored);
    assert_eq!(detail["text"], "original fixture");
    assert_eq!(
        history
            .command("clipboard_delete", json!({"id":restored}), NOW)
            .unwrap()["removed"],
        1
    );
    assert_eq!(
        client
            .call(json!({"method":"get","type":KIND,"id":original}))
            .unwrap()["deleted"],
        false
    );
}

#[test]
fn missing_legacy_png_is_reported_without_blocking_text_or_new_capture() {
    let root = TempDir::new().unwrap();
    let mut old = Store::open(root.path(), NOW).unwrap();
    old.capture(text("still readable"), NOW).unwrap();
    let fixture = image();
    old.capture(fixture.clone(), NOW).unwrap();
    old.flush().unwrap();
    drop(old);
    let legacy = root.path().join("clipboard");
    let before = fs::read(legacy.join("history.sqlite3")).unwrap();
    let png = legacy.join("images").join(format!(
        "{}.png",
        fixture["image"]["hash"].as_str().unwrap()
    ));
    // Move only the synthetic source fixture, then restore it to exercise retry.
    let backup = root.path().join("missing-image.fixture");
    fs::rename(&png, &backup).unwrap();
    let (_, client) = host();
    let mut history = History::open(client.clone(), root.path()).unwrap();
    assert!(history.import_warning());
    assert_eq!(
        history.command("clipboard_list", json!({}), NOW).unwrap()["total"],
        1
    );
    history.capture(text("fresh capture"), NOW).unwrap();
    assert_eq!(fs::read(legacy.join("history.sqlite3")).unwrap(), before);
    fs::rename(backup, png).unwrap();
    let mut history = History::open(client, root.path()).unwrap();
    assert!(!history.import_warning());
    assert_eq!(
        history.command("clipboard_list", json!({}), NOW).unwrap()["total"],
        3
    );
}

#[test]
fn restart_retires_only_local_abandoned_capture_placeholders() {
    let root = TempDir::new().unwrap();
    let (_, client) = host();
    let ids = [
        "a0000000-0000-4000-8000-000000000001",
        "a0000000-0000-4000-8000-000000000002",
        "a0000000-0000-4000-8000-000000000003",
    ];
    for (id, private) in ids.into_iter().zip([
        json!({"capturePending":true}),
        json!({"legacyImageHash":"preserve for import"}),
        Value::Null,
    ]) {
        client.call(json!({"method":"put","type":KIND,"id":id,"expectedRevision":0,"data":{"pending":true},"privateData":private})).unwrap();
    }
    History::open(client.clone(), root.path()).unwrap();
    for (index, id) in ids.into_iter().enumerate() {
        assert_eq!(
            client
                .call(json!({"method":"get","type":KIND,"id":id}))
                .unwrap()["deleted"],
            index == 0
        );
    }
}

#[test]
fn metadata_operations_omit_full_text_but_search_still_matches_after_preview() {
    let root = TempDir::new().unwrap();
    let (token, client) = host();
    let mut history = History::open(client, root.path()).unwrap();
    let body = format!("{} hidden needle", "x".repeat(3000));
    history.capture(text(&body), NOW).unwrap();
    let calls = || {
        let state = brokers().lock().unwrap();
        let h = state.get(&token).unwrap();
        (h.list_calls, h.full_list_calls)
    };
    let before = calls();
    assert_eq!(
        history
            .command("clipboard_list", json!({"limit":1}), NOW)
            .unwrap()["total"],
        1
    );
    assert_eq!(history.stats().unwrap(), (1, body.len() as u64));
    history.capture(text(&body), NOW + 1).unwrap();
    assert_eq!(
        calls().1,
        before.1,
        "normal list, stats and dedup must not download full text"
    );
    assert_eq!(
        history
            .command("clipboard_list", json!({"query":"hidden NEEDLE"}), NOW)
            .unwrap()["total"],
        1
    );
    assert!(calls().1 > before.1);
}

#[test]
fn large_page_is_negotiated_down_when_host_caps_list_at_20() {
    let root = TempDir::new().unwrap();
    let (token, client) = host();
    brokers().lock().unwrap().get_mut(&token).unwrap().max_list_limit = Some(20);
    let mut history = History::open(client, root.path()).unwrap();
    assert!(history.capture(text("legacy host row"), NOW).unwrap());
    assert_eq!(
        history.command("clipboard_list", json!({}), NOW).unwrap()["total"],
        1
    );
    let state = brokers().lock().unwrap();
    let limits = &state.get(&token).unwrap().list_limits;
    assert!(limits.contains(&200), "should try the larger 200-row page first");
    assert!(
        limits.iter().all(|limit| *limit == 200 || *limit == 20),
        "only the negotiated 200/20 page sizes should be used"
    );
    let first_20 = limits.iter().position(|limit| *limit == 20).unwrap();
    assert!(
        limits[first_20..].iter().all(|limit| *limit == 20),
        "once negotiated down, no later request may use 200"
    );
}
