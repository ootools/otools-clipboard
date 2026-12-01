# Native contract

## FFI and lifecycle

`otools_plugin_invoke` and optional `otools_plugin_on_event` both use
`extern "C" fn(*const u8, usize, *mut usize) -> *mut u8`.
`otools_plugin_free(*mut u8, usize)` releases the reply; the host must supply the exact returned length and free exactly once.
Standard replies are `{ok:true,data}` or `{ok:false,error}`. Parser, storage, source and panic errors are safe codes, never captured text/base64 or an original dependency error message. The FFI envelope is bounded to 32 MiB (including JSON escapes); content-specific limits below remain stricter. A thread-local guarded-scope panic hook suppresses potentially private panic messages without suppressing other threads' prior diagnostics.

The loader also calls `otools_plugin_bind_data` with the native data v1 descriptor. The plugin copies the lease token and requires image retry and list projection capabilities before storage starts. No writable legacy storage fallback is used.

Event envelope fields are camelCase `{schemaVersion:1,topic,sessionId,seq,timestamp,pluginDir,pluginDataDir,payload}`. Timestamps are Unix milliseconds.

- `host.events.started` opens the canonical data root and ACKs mailbox admission; the worker initializes data/settings and performs migration asynchronously. `ready` stays false until initialization completes. Same-root/same-session repeats are idempotent and do not reset sequence or spawn a worker. Root changes are refused until a joined stop.
- Ordinary invoke may initialize the same storage for UI history commands but never enables recording. Missing `pluginDataDir` reports `ready:false`, `recording:false`, `sourceStatus:"unavailable"`; no hidden fallback directory exists.
- `clipboard.changed` may include both `text:{text,hash}` and `image:{pngBase64,width,height,hash}`. ACK means enqueue admission, not durable capture; queued invalid/paused/stale/over-capacity content may be ignored or rejected by storage with status updated.
- `host.events.status` consumes `{source:"clipboard",state:"ready"|"busy"|"unavailable"|"unsupported"|"idle",code?,skippedItems?,droppedEvents?}`. State maps to `sourceStatus`; optional arbitrary `code` is not echoed. Recording requires initialized store, started admission, unpaused settings, healthy `ready` source and no storage error.
- Global host sequence gaps are only observations, not real drop counts. `droppedEvents` combines local count/byte/epoch drops and host-provided actual source drops.
- `host.events.stopped` and reserved invoke `__otools_shutdown__` stop admission, drain queued work, join the sole worker, then ACK. A timeout retains the old handle and blocks replacement; no duplicate writer is started.

One worker owns the broker client and migration lifecycle. Event callbacks only parse/admit bounded work (64 content items / 32 MiB; oldest content evicted, commands/lifecycle preserved). UI commands are serialized, count-bounded (32 pending) and payload-bounded (64 KiB), with 1700 ms response timeout/cancellation of work not yet begun. A timed-out command already executing may still commit; refresh settings/history to observe its final persisted outcome. Migration checks stop between old rows; a running local I/O operation cannot safely be forcibly cancelled. Native image operations return `storageBusy` instead of waiting for a sync-held attachment lock. Pausing/resuming immediately changes an admission epoch; queued older epochs cannot be recorded after resume. Resume also establishes an observed-time cutoff, so host-queued copies from before/during pause cannot be backfilled after callback delivery. Events in the resume millisecond are conservatively skipped. A capture already executing before pause is allowed to finish, while queued pre-pause work is discarded. Invalid request/not-found errors are returned to their caller without changing the recorder's storage-health status.

## UI methods

- `clipboard_list({query?,kind?:"all"|"text"|"image",pinnedOnly?,offset?,limit?,from?,until?})` → `{items,total,offset,limit}`. Default limit 50, maximum 100. Query is a literal text substring (SQLite ASCII case-folding); `%` / `_` are not wildcards. `from`/`until` are an optional half-open `[from, until)` window in Unix ms over `last_copied_at`; both bounds must be sent together with `from <= until <= 2^53-1`, otherwise `invalidFilter`. Ordering: pinned first, then most recent. No PNG or full text bodies in list.
- `HistoryItem` → `{id,kind,hash,preview,byteSize,width?,height?,createdAt,lastCopiedAt,copyCount,pinned}`. IDs are canonical UUIDs or host conflict copies named `restored-<uuid>`; hashes are lower-case 64 hex. The broker envelope ID is authoritative. Preview is at most 256 Unicode scalars; image preview is dimensions.
- `clipboard_get({id})` → `HistoryItem & {text?:string}`.
- `clipboard_get_image({id,thumbnail?:boolean})` → `{dataUrl,width,height}`. Thumbnail dimensions fit within 256×256 and describe the returned PNG, not the original.
- `clipboard_set_pinned({id,pinned})` → `{removed:0}`; `clipboard_delete({id})` → `{removed:number}`; `clipboard_clear({includePinned?,from?,until?})` → `{removed:number}` (default excludes pins). With `from`/`until`, deletion is limited to the same half-open `last_copied_at` window as `clipboard_list`; the bounds must arrive as a valid pair, otherwise `invalidFilter`.
- `clipboard_get_settings` / `clipboard_update_settings({maxEntries?,retentionDays?,maxBytes?,paused?})` → `{maxEntries,retentionDays,maxBytes,paused}`. Defaults 500/30/268435456/false. Numeric fields are positive JavaScript safe integers; zero, fractional, negative and unsafe values are rejected.
- `clipboard_status` → `{ready,recording,paused,totalEntries,storageBytes,droppedEvents,lastError:string|null,sourceStatus,legacyImportIncomplete?}`. `storageBytes` counts current live content, including pins, not physical disk usage.
- `poll_events` → `{events:[{topic:"clipboard:changed"|"clipboard:status",payload:{}}]}`. Coalesced invalidations only, never content.

## Persistence and validation

The authority is the host's `clipboard.history.v1` (public record data and PNG references) and `clipboard.local.v1` (device settings and import receipt, never synchronized). The old `<pluginDataDir>/clipboard/` database and PNGs are read-only import sources, not runtime fallback stores. Existing record UUIDs, data and tombstones win. Missing PNGs are skipped with a warning and can be retried on a later launch. Text that cannot fit in the host resource envelope is left in the old database with an import warning. Other corruption fails explicitly and does not reset or delete the old database.

Text hashes use `b"otools:clipboard:text:v1\0" + UTF8`; input is at most 1 MiB, and the serialized broker resource must also fit its record budget. PNG hashes use `b"otools:clipboard:image:v1\0" + width(u64 LE) + height(u64 LE) + RGBA`; input is limited to 16 MiB, dimensions ≤16384, and ≤32,000,000 pixels. The decoder checks dimensions and hashes before accepting imported images or serving previews.

The native broker's optional `omitDataFields` avoids crossing the callback with full text for metadata scans. Text searches still read text to match beyond the preview. A pending image parent contains no clipboard content and is not shown; the final descriptor is saved with CAS, and identical retries can reuse the same attachment binding. An abandoned, locally marked live-capture parent is tombstoned on restart. The existing unified store can retain physical PNG bytes for sync/recovery after a history row is deleted.

Automatic retention applies only to locally originated/imported unpinned rows, not rows received from another device. Explicit deletion and automatic pruning of local rows can both produce deletions on other devices if history sync is enabled. History never automatically enables or schedules WebDAV sync and never writes the system clipboard. The host has a separate default-off macOS/Windows/Linux handoff setting (Linux requires X11 with XFixes or a supported single-seat Wayland data-control session) for new OS copy events; the plugin history store and history replay are not handoff inputs. No encryption-at-rest or content-classification guarantee is made.
