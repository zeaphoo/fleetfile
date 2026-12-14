use std::collections::{HashMap, HashSet};
use std::io::Read as _;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use axum::{
    body::Body,
    extract::{
        ws::{Message, WebSocket},
        Query, State, WebSocketUpgrade,
    },
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Json, Response},
    routing::{get, post, put},
    Router,
};
use fleetfile_core::{ConflictInfo, DriveInfo, Entry, TextFile, UserDirs};
use futures_util::{SinkExt, StreamExt};
use notify::Watcher;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tower_http::services::{ServeDir, ServeFile};

mod pty;
mod settings;

// ── Shared state ───────────────────────────────────────────────────────────

type EventTx = tokio::sync::broadcast::Sender<String>;

#[derive(Clone)]
struct AppState {
    /// Broadcast of JSON event strings pushed to all WebSocket clients.
    events: EventTx,
    /// Directory watcher + set of watched paths.
    watch: Arc<WatchHub>,
    /// Operation ids the client asked to cancel.
    cancels: Arc<Mutex<HashSet<String>>>,
    op_counter: Arc<AtomicU64>,
    /// PTY sessions for the terminal.
    pty_hub: pty::PtyHub,
    /// Persistent preferences (per-folder view settings, folder colors).
    prefs: Arc<settings::SettingsStore>,
    /// Renderer heartbeats: `client` label -> last beat.
    heartbeats: Arc<Mutex<HashMap<String, Beat>>>,
    /// Long-running file operations currently in flight.
    ops: Arc<AtomicUsize>,
    /// Bound on concurrent (CPU-heavy) thumbnail decodes.
    thumbs: Arc<tokio::sync::Semaphore>,
}

/// One renderer heartbeat: when it arrived, and the UI language of that page.
struct Beat {
    at: Instant,
    /// The page's UI language (`localStorage["fleetfile:lang"]` or
    /// `navigator.language`). Only ever used to pick one of the shell's
    /// built-in strings.
    lang: Option<String>,
}

/// RAII counter for long-running operations, so `/api/desktop/running` can tell
/// the desktop shell not to quit silently in the middle of a copy.
struct OpGuard(Arc<AtomicUsize>);

impl OpGuard {
    fn begin(state: &AppState) -> Self {
        state.ops.fetch_add(1, Ordering::SeqCst);
        Self(Arc::clone(&state.ops))
    }
}

impl Drop for OpGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

struct WatchHub {
    watcher: tokio::sync::Mutex<Option<notify::RecommendedWatcher>>,
    watched: tokio::sync::Mutex<HashSet<String>>,
}

impl WatchHub {
    fn new(events: EventTx) -> Self {
        let (evt_tx, mut evt_rx) = tokio::sync::mpsc::unbounded_channel::<notify::Event>();
        let watcher =
            notify::recommended_watcher(move |res: Result<notify::Event, notify::Error>| {
                if let Ok(ev) = res {
                    let _ = evt_tx.send(ev);
                }
            })
            .expect("failed to create file watcher");

        // Debounced relay: one dir-changed event per directory per ~250ms window.
        let fwd = events.clone();
        tokio::spawn(async move {
            let mut pending: std::collections::HashMap<String, tokio::task::JoinHandle<()>> =
                std::collections::HashMap::new();
            while let Some(ev) = evt_rx.recv().await {
                let Some(p) = ev.paths.first() else { continue };
                let dir = if p.is_dir() {
                    p.clone()
                } else {
                    p.parent()
                        .map(|x| x.to_path_buf())
                        .unwrap_or_else(|| p.clone())
                };
                let key = normalize_path(&dir.to_string_lossy());
                if pending.contains_key(&key) {
                    continue;
                }
                let tx = fwd.clone();
                let k = key.clone();
                let handle = tokio::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(250)).await;
                    let _ = tx.send(json!({"type":"dir-changed","path": k}).to_string());
                });
                pending.insert(key, handle);
                pending.retain(|_, h| !h.is_finished());
            }
        });

        Self {
            watcher: tokio::sync::Mutex::new(Some(watcher)),
            watched: tokio::sync::Mutex::new(HashSet::new()),
        }
    }

    async fn watch(&self, path: &str) {
        let key = normalize_path(path);
        {
            let mut seen = self.watched.lock().await;
            if !seen.insert(key.clone()) {
                return;
            }
        }
        let mut guard = self.watcher.lock().await;
        if let Some(w) = guard.as_mut() {
            if let Err(e) = w.watch(Path::new(path), notify::RecursiveMode::NonRecursive) {
                eprintln!("[watch] watch({}) failed: {}", path, e);
            }
        }
    }

    async fn unwatch(&self, path: &str) {
        let key = normalize_path(path);
        {
            let mut seen = self.watched.lock().await;
            if !seen.remove(&key) {
                return;
            }
        }
        let mut guard = self.watcher.lock().await;
        if let Some(w) = guard.as_mut() {
            let _ = w.unwatch(Path::new(path));
        }
    }
}

fn normalize_path(p: &str) -> String {
    p.replace('\\', "/").trim_end_matches('/').to_string()
}

fn next_op_id(state: &AppState) -> String {
    let n = state.op_counter.fetch_add(1, Ordering::Relaxed);
    format!("op-{}", n)
}

// ── Request / response types ───────────────────────────────────────────────

#[derive(Deserialize)]
struct PathQuery {
    path: String,
}

#[derive(Deserialize)]
struct CopyMoveRequest {
    source: String,
    destination: String,
    /// Optional shared operation id (client batch). Omit to let the server generate one.
    op: Option<String>,
}

#[derive(Deserialize)]
struct RenameRequest {
    old_path: String,
    new_path: String,
}

#[derive(Deserialize)]
struct DeleteRequest {
    path: String,
    to_trash: bool,
}

#[derive(Deserialize)]
struct CreateRequest {
    path: String,
}

#[derive(Deserialize)]
struct ConflictRequest {
    sources: Vec<String>,
    destination_dir: String,
}

#[derive(Deserialize)]
struct RenameDestRequest {
    destination_dir: String,
    file_name: String,
}

#[derive(Deserialize)]
struct SearchRequest {
    path: String,
    q: String,
    limit: Option<usize>,
}

#[derive(Deserialize)]
struct TrashIdRequest {
    id: String,
}

#[derive(Deserialize)]
struct TrashPathRequest {
    path: String,
}

#[derive(Deserialize)]
struct ThumbQuery {
    path: String,
    size: Option<u32>,
    /// Content version (`entry.modified`). When present the response is marked
    /// immutable, so the browser never revalidates a thumbnail of a file it has
    /// already seen at that version.
    v: Option<String>,
}

#[derive(Deserialize)]
struct BulkRenameRequest {
    dir: String,
    files: Vec<String>,
    rules: fleetfile_core::BulkRenameRules,
    dry_run: Option<bool>,
}

#[derive(Deserialize)]
struct WriteTextRequest {
    path: String,
    content: String,
}

#[derive(Deserialize)]
struct CompressRequest {
    sources: Vec<String>,
    destination: String,
    format: String,
    level: Option<u32>,
    /// Optional shared operation id (client batch); omit to let the server generate one.
    op: Option<String>,
}

#[derive(Deserialize)]
struct ExtractRequest {
    archive: String,
    destination: String,
    password: Option<String>,
    op: Option<String>,
}

#[derive(Deserialize)]
struct HashQuery {
    path: String,
    algo: Option<String>,
}

#[derive(Deserialize)]
struct FolderCompareRequest {
    left: String,
    right: String,
}

#[derive(Deserialize)]
struct DuplicatesRequest {
    dir: String,
    min_size: Option<u64>,
}

#[derive(Serialize)]
struct ErrorResponse {
    error: String,
}

type AppResult = Result<Json<serde_json::Value>, (StatusCode, Json<ErrorResponse>)>;

fn err(e: impl std::fmt::Display) -> (StatusCode, Json<ErrorResponse>) {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(ErrorResponse {
            error: e.to_string(),
        }),
    )
}

// ── Progress-aware copy / move ─────────────────────────────────────────────

#[derive(Debug)]
struct ProgressMsg {
    op: String,
    done: u64,
    total: u64,
}

/// Shared progress callback handed into `'static` storage (the RAR extraction
/// writer needs it inside `Box<dyn Write>`). Held behind a lock so borrowed
/// callers (zip/tar/7z) and owning callers (rar) can both drive it.
type ProgressRc = Arc<Mutex<Option<fleetfile_core::ProgressBox>>>;

/// Run a blocking op (copy/move/compress/extract) that reports per-op byte
/// progress over the WebSocket event stream and cooperates with cancellation.
/// `work` receives the shared progress bridge; returning `false` from the
/// callback aborts the op.
async fn drive_progress_op<F>(state: AppState, op: Option<String>, work: F) -> AppResult
where
    F: FnOnce(&ProgressRc) -> Result<(), fleetfile_core::CoreError> + Send + 'static,
{
    // copy/move/compress/extract all land here; the shell warns before quitting
    // while one of them is still running.
    let _busy = OpGuard::begin(&state);
    let op = op.unwrap_or_else(|| next_op_id(&state));
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<ProgressMsg>();
    let events_tx = state.events.clone();
    let cancels = state.cancels.clone();
    let op_id = op.clone();

    let bridge: ProgressRc = Arc::new(Mutex::new(None));
    let task_bridge = bridge.clone();
    let task = tokio::task::spawn_blocking(move || {
        let cb = move |done: u64, total: u64| {
            if cancels.lock().unwrap().contains(&op_id) {
                return false;
            }
            let _ = tx.send(ProgressMsg {
                op: op_id.clone(),
                done,
                total,
            });
            true
        };
        *task_bridge.lock().unwrap() = Some(Box::new(cb));
        work(&task_bridge)
    });

    let fwd_events = events_tx.clone();
    let fwd_task = tokio::spawn(async move {
        while let Some(m) = rx.recv().await {
            let _ = fwd_events.send(
                json!({"type":"progress","op":m.op,"done":m.done,"total":m.total}).to_string(),
            );
        }
    });

    let join_result = task.await.map_err(|e| err(e))?;
    // Release the boxed callback (it owns the progress `tx`); the forward
    // task only ends once every sender is dropped.
    drop(bridge);
    let _ = fwd_task.await;

    match join_result {
        Ok(()) => {
            let _ = events_tx.send(json!({"type":"op-done","op":op}).to_string());
            Ok(Json(serde_json::json!(null)))
        }
        Err(e) => {
            let cancelled = state.cancels.lock().unwrap().remove(&op);
            let payload =
                json!({"type":"op-error","op":op,"error":e.to_string(),"cancelled":cancelled});
            let _ = events_tx.send(payload.to_string());
            if cancelled {
                // Treat a user-cancelled operation as a graceful no-op response.
                Ok(Json(serde_json::json!(null)))
            } else {
                Err(err(e))
            }
        }
    }
}

/// Reborrow the boxed callback as a `&mut Option<&mut ProgressFn>` for the
/// zip/tar/7z/rars-write style in-process APIs.
fn with_borrowed<R>(
    bridge: &ProgressRc,
    f: impl FnOnce(&mut Option<&mut fleetfile_core::ProgressFn>) -> R,
) -> R {
    let mut guard = bridge.lock().unwrap();
    let mut prog: Option<&mut fleetfile_core::ProgressFn> = guard.as_mut().map(|b| b.as_mut());
    f(&mut prog)
}

// ── REST handlers ──────────────────────────────────────────────────────────

async fn read_dir(
    Query(q): Query<PathQuery>,
) -> Result<Json<Vec<Entry>>, (StatusCode, Json<ErrorResponse>)> {
    fleetfile_core::read_dir(&q.path).map(Json).map_err(err)
}

async fn list_drives() -> Json<Vec<DriveInfo>> {
    Json(fleetfile_core::list_drives())
}

async fn user_dirs() -> Result<Json<UserDirs>, (StatusCode, Json<ErrorResponse>)> {
    fleetfile_core::user_dirs().map(Json).map_err(err)
}

async fn copy_entry(State(state): State<AppState>, Json(req): Json<CopyMoveRequest>) -> AppResult {
    let source = req.source;
    let destination = req.destination;
    let op = req.op;
    drive_progress_op(state, op, move |bridge| {
        with_borrowed(bridge, |p| {
            fleetfile_core::copy_entry_with_progress(&source, &destination, p.take())
        })
    })
    .await
}

async fn move_entry(State(state): State<AppState>, Json(req): Json<CopyMoveRequest>) -> AppResult {
    let source = req.source;
    let destination = req.destination;
    let op = req.op;
    drive_progress_op(state, op, move |bridge| {
        with_borrowed(bridge, |p| {
            fleetfile_core::move_entry_with_progress(&source, &destination, p.take())
        })
    })
    .await
}

async fn rename_entry(Json(req): Json<RenameRequest>) -> AppResult {
    tokio::task::spawn_blocking(move || fleetfile_core::rename_entry(&req.old_path, &req.new_path))
        .await
        .map_err(|e| err(e))?
        .map_err(err)?;
    Ok(Json(serde_json::json!(null)))
}

async fn delete_entry(Json(req): Json<DeleteRequest>) -> AppResult {
    let path = req.path;
    let to_trash = req.to_trash;
    tokio::task::spawn_blocking(move || fleetfile_core::delete_entry(&path, to_trash))
        .await
        .map_err(|e| err(e))?
        .map_err(err)?;
    Ok(Json(serde_json::json!(null)))
}

async fn create_file(Json(req): Json<CreateRequest>) -> AppResult {
    tokio::task::spawn_blocking(move || fleetfile_core::create_file(&req.path))
        .await
        .map_err(|e| err(e))?
        .map_err(err)?;
    Ok(Json(serde_json::json!(null)))
}

async fn create_dir(Json(req): Json<CreateRequest>) -> AppResult {
    tokio::task::spawn_blocking(move || fleetfile_core::create_dir(&req.path))
        .await
        .map_err(|e| err(e))?
        .map_err(err)?;
    Ok(Json(serde_json::json!(null)))
}

async fn check_conflicts(
    Json(req): Json<ConflictRequest>,
) -> Result<Json<Vec<ConflictInfo>>, (StatusCode, Json<ErrorResponse>)> {
    let sources = req.sources;
    let destination_dir = req.destination_dir;
    tokio::task::spawn_blocking(move || fleetfile_core::check_conflicts(&sources, &destination_dir))
        .await
        .map_err(|e| err(e))?
        .map(Json)
        .map_err(err)
}

async fn get_rename_destination(
    Json(req): Json<RenameDestRequest>,
) -> Result<Json<String>, (StatusCode, Json<ErrorResponse>)> {
    let destination_dir = req.destination_dir;
    let file_name = req.file_name;
    tokio::task::spawn_blocking(move || {
        fleetfile_core::generate_rename_destination(Path::new(&destination_dir), &file_name)
    })
    .await
    .map_err(|e| err(e))?
    .map(Json)
    .map_err(err)
}

async fn read_text_file(
    Query(q): Query<PathQuery>,
) -> Result<Json<TextFile>, (StatusCode, Json<ErrorResponse>)> {
    let path = q.path;
    tokio::task::spawn_blocking(move || fleetfile_core::read_text_file(&path))
        .await
        .map_err(|e| err(e))?
        .map(Json)
        .map_err(err)
}

async fn get_properties(
    Query(q): Query<PathQuery>,
) -> Result<Json<fleetfile_core::FileProperties>, (StatusCode, Json<ErrorResponse>)> {
    let path = q.path;
    tokio::task::spawn_blocking(move || fleetfile_core::get_properties(&path))
        .await
        .map_err(|e| err(e))?
        .map(Json)
        .map_err(err)
}

async fn search_files(
    Query(q): Query<SearchRequest>,
) -> Result<Json<Vec<Entry>>, (StatusCode, Json<ErrorResponse>)> {
    let path = q.path;
    let query = q.q;
    let limit = q.limit.unwrap_or(200);
    tokio::task::spawn_blocking(move || fleetfile_core::search_files(&path, &query, limit))
        .await
        .map_err(|e| err(e))?
        .map(Json)
        .map_err(err)
}

async fn list_trash(
) -> Result<Json<Vec<fleetfile_core::TrashItemInfo>>, (StatusCode, Json<ErrorResponse>)> {
    tokio::task::spawn_blocking(fleetfile_core::list_trash)
        .await
        .map_err(|e| err(e))?
        .map(Json)
        .map_err(err)
}

async fn restore_trash(Json(req): Json<TrashIdRequest>) -> AppResult {
    let id = req.id;
    tokio::task::spawn_blocking(move || fleetfile_core::restore_trash_item(&id))
        .await
        .map_err(|e| err(e))?
        .map_err(err)?;
    Ok(Json(serde_json::json!(null)))
}

async fn purge_trash(Json(req): Json<TrashIdRequest>) -> AppResult {
    let id = req.id;
    tokio::task::spawn_blocking(move || fleetfile_core::purge_trash_item(&id))
        .await
        .map_err(|e| err(e))?
        .map_err(err)?;
    Ok(Json(serde_json::json!(null)))
}

async fn empty_trash() -> AppResult {
    tokio::task::spawn_blocking(fleetfile_core::empty_trash)
        .await
        .map_err(|e| err(e))?
        .map_err(err)?;
    Ok(Json(serde_json::json!(null)))
}

async fn restore_trash_by_path(Json(req): Json<TrashPathRequest>) -> AppResult {
    let path = req.path;
    tokio::task::spawn_blocking(move || fleetfile_core::restore_trash_item_by_original(&path))
        .await
        .map_err(|e| err(e))?
        .map_err(err)?;
    Ok(Json(serde_json::json!(null)))
}

/// How many thumbnails may be decoded at the same time. Decoding is CPU-bound
/// (a 9 MB photo takes ~200 ms), so leaving it unbounded saturates every core
/// when a folder of images is opened.
fn thumbnail_permits() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .clamp(1, 8)
}

async fn thumbnail(
    State(state): State<AppState>,
    Query(q): Query<ThumbQuery>,
    headers: HeaderMap,
) -> Response {
    let path = q.path;
    let size = q.size.unwrap_or(128).clamp(32, 512);

    // Answer revalidation from metadata alone: no decode when the client
    // already has this version.
    let Some(etag) = fleetfile_core::thumbnail_etag(&path, size) else {
        return (
            StatusCode::NOT_FOUND,
            [(header::CONTENT_TYPE, "application/json")],
            format!(
                "{{\"error\":\"not a thumbnailable file: {}\"}}",
                path.escape_default()
            ),
        )
            .into_response();
    };
    let quoted = format!("\"{etag}\"");
    // With a `v=` version in the URL the bytes for that URL can never change,
    // so the browser may keep them forever; without it, revalidate (cheap 304).
    let cache_control = if q.v.is_some() {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    };
    let matches = headers
        .get(header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.split(',').any(|t| t.trim() == quoted))
        .unwrap_or(false);

    if matches {
        return (
            StatusCode::NOT_MODIFIED,
            [
                (header::ETAG, quoted),
                (header::CACHE_CONTROL, cache_control.to_string()),
            ],
            Body::empty(),
        )
            .into_response();
    }

    let permit = Arc::clone(&state.thumbs).acquire_owned().await;
    let result =
        tokio::task::spawn_blocking(move || fleetfile_core::make_thumbnail_cached(&path, size))
            .await;
    drop(permit);

    match result {
        Ok(Ok(thumb)) => (
            StatusCode::OK,
            [
                (header::CONTENT_TYPE, "image/png".to_string()),
                (header::ETAG, quoted),
                (header::CACHE_CONTROL, cache_control.to_string()),
                (
                    header::HeaderName::from_static("x-thumb-cache"),
                    if thumb.cache_hit { "hit" } else { "miss" }.to_string(),
                ),
            ],
            thumb.bytes,
        )
            .into_response(),
        Ok(Err(e)) => err(e).into_response(),
        Err(e) => err(e).into_response(),
    }
}

async fn bulk_rename(
    Json(req): Json<BulkRenameRequest>,
) -> Result<Json<Vec<fleetfile_core::BulkRenameResult>>, (StatusCode, Json<ErrorResponse>)> {
    let dir = req.dir;
    let files = req.files;
    let rules = req.rules;
    let dry_run = req.dry_run.unwrap_or(false);
    tokio::task::spawn_blocking(move || fleetfile_core::bulk_rename(&dir, &files, &rules, dry_run))
        .await
        .map_err(|e| err(e))?
        .map(Json)
        .map_err(err)
}

async fn write_text(Json(req): Json<WriteTextRequest>) -> AppResult {
    let path = req.path;
    let content = req.content;
    tokio::task::spawn_blocking(move || fleetfile_core::write_text_file(&path, &content))
        .await
        .map_err(|e| err(e))?
        .map_err(err)?;
    Ok(Json(serde_json::json!(null)))
}

async fn list_templates(
) -> Result<Json<Vec<fleetfile_core::FileTemplate>>, (StatusCode, Json<ErrorResponse>)> {
    Ok(Json(fleetfile_core::list_templates()))
}

async fn compress_files(
    State(state): State<AppState>,
    Json(req): Json<CompressRequest>,
) -> AppResult {
    let sources = req.sources;
    let destination = req.destination;
    let format = req.format;
    let level = req.level.unwrap_or(6);
    let op = req.op;
    // zip/tar/7z/rar are all implemented in-process with progress + cancel.
    drive_progress_op(state, op, move |bridge| {
        with_borrowed(bridge, |p| {
            fleetfile_core::compress_files_with_progress(&sources, &destination, &format, level, p)
        })
    })
    .await
}

async fn extract_archive(
    State(state): State<AppState>,
    Json(req): Json<ExtractRequest>,
) -> AppResult {
    let archive = req.archive;
    let destination = req.destination;
    let password = req.password;
    let op = req.op;
    drive_progress_op(state, op, move |bridge| {
        // RAR extraction needs the shared boxed callback (its writer API owns
        // the callback inside `Box<dyn Write>`); everything else borrows.
        if archive.to_ascii_lowercase().ends_with(".rar") {
            fleetfile_core::extract_rar_with_progress(
                &archive,
                &destination,
                password.as_deref(),
                bridge,
            )
        } else {
            with_borrowed(bridge, |p| {
                fleetfile_core::extract_archive_with_progress(
                    &archive,
                    &destination,
                    password.as_deref(),
                    p,
                )
            })
        }
    })
    .await
}

async fn archive_info(
    Query(q): Query<HashQuery>,
) -> Result<Json<Vec<fleetfile_core::ArchiveEntryInfo>>, (StatusCode, Json<ErrorResponse>)> {
    let path = q.path;
    tokio::task::spawn_blocking(move || fleetfile_core::list_archive(&path, None))
        .await
        .map_err(|e| err(e))?
        .map(Json)
        .map_err(err)
}

async fn hash_file(
    State(state): State<AppState>,
    Query(q): Query<HashQuery>,
) -> Result<Json<fleetfile_core::HashInfo>, (StatusCode, Json<ErrorResponse>)> {
    let _busy = OpGuard::begin(&state);
    let path = q.path;
    let algo = q.algo.unwrap_or_else(|| "sha256".into());
    tokio::task::spawn_blocking(move || fleetfile_core::hash_file(&path, &algo))
        .await
        .map_err(|e| err(e))?
        .map(Json)
        .map_err(err)
}

async fn office_text(
    Query(q): Query<PathQuery>,
) -> Result<Json<fleetfile_core::OfficeText>, (StatusCode, Json<ErrorResponse>)> {
    let path = q.path;
    tokio::task::spawn_blocking(move || fleetfile_core::office_text(&path))
        .await
        .map_err(|e| err(e))?
        .map(Json)
        .map_err(err)
}

async fn folder_compare(
    State(state): State<AppState>,
    Json(req): Json<FolderCompareRequest>,
) -> Result<Json<Vec<fleetfile_core::CompareEntry>>, (StatusCode, Json<ErrorResponse>)> {
    let _busy = OpGuard::begin(&state);
    let left = req.left;
    let right = req.right;
    tokio::task::spawn_blocking(move || fleetfile_core::folder_compare(&left, &right))
        .await
        .map_err(|e| err(e))?
        .map(Json)
        .map_err(err)
}

async fn duplicates(
    State(state): State<AppState>,
    Json(req): Json<DuplicatesRequest>,
) -> Result<Json<Vec<fleetfile_core::DuplicateGroup>>, (StatusCode, Json<ErrorResponse>)> {
    let _busy = OpGuard::begin(&state);
    let dir = req.dir;
    let min_size = req.min_size.unwrap_or(0);
    tokio::task::spawn_blocking(move || fleetfile_core::find_duplicates(&dir, min_size))
        .await
        .map_err(|e| err(e))?
        .map(Json)
        .map_err(err)
}

async fn sevenz_status() -> Json<serde_json::Value> {
    // 7z and RAR are implemented in-process (sevenz-rust2 / rars); nothing
    // external to probe.
    Json(serde_json::json!({
        "available": true,
        "binary": null,
        "rars": { "available": true, "binary": null },
    }))
}

// ── Preferences (per-folder view settings + folder colors) ────────────────

#[derive(Deserialize)]
struct FolderViewRequest {
    path: String,
    view_mode: Option<String>,
    sort_by: Option<String>,
    sort_order: Option<String>,
    group_by_date: Option<bool>,
}

#[derive(Deserialize)]
struct FolderColorRequest {
    path: String,
    color_id: String,
}

async fn get_preferences(State(state): State<AppState>) -> AppResult {
    let data = state.prefs.snapshot().await.map_err(err)?;
    Ok(Json(
        serde_json::to_value(data).unwrap_or_else(|_| json!({})),
    ))
}

async fn put_folder_view(
    State(state): State<AppState>,
    Json(req): Json<FolderViewRequest>,
) -> AppResult {
    let merged = state
        .prefs
        .update_folder_view(
            &req.path,
            &settings::FolderViewSettings {
                view_mode: req.view_mode,
                sort_by: req.sort_by,
                sort_order: req.sort_order,
                group_by_date: req.group_by_date,
            },
        )
        .await
        .map_err(err)?;
    Ok(Json(
        serde_json::to_value(merged).unwrap_or_else(|_| json!({})),
    ))
}

async fn delete_folder_view(
    State(state): State<AppState>,
    Query(q): Query<PathQuery>,
) -> AppResult {
    state.prefs.remove_folder_view(&q.path).await.map_err(err)?;
    Ok(Json(json!(null)))
}

async fn put_folder_color(
    State(state): State<AppState>,
    Json(req): Json<FolderColorRequest>,
) -> AppResult {
    state
        .prefs
        .set_folder_color(&req.path, &req.color_id)
        .await
        .map_err(err)?;
    Ok(Json(json!(null)))
}

async fn delete_folder_color(
    State(state): State<AppState>,
    Query(q): Query<PathQuery>,
) -> AppResult {
    state
        .prefs
        .remove_folder_color(&q.path)
        .await
        .map_err(err)?;
    Ok(Json(json!(null)))
}

async fn pty_ws_handler(ws: WebSocketUpgrade, State(state): State<AppState>) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_pty_socket(socket, state))
}

async fn handle_pty_socket(socket: WebSocket, state: AppState) {
    let (mut sender, mut receiver) = socket.split();
    let (out_tx, mut out_rx) = tokio::sync::mpsc::unbounded_channel::<String>();

    let mut send_task = tokio::spawn(async move {
        while let Some(msg) = out_rx.recv().await {
            if sender.send(Message::Text(msg.into())).await.is_err() {
                break;
            }
        }
    });

    let hub = state.pty_hub.clone();
    let mut spawned: Vec<String> = Vec::new();
    while let Some(Ok(msg)) = receiver.next().await {
        match msg {
            Message::Text(text) => {
                if let Ok(cmd) = serde_json::from_str::<pty::PtyMsg>(&text) {
                    match cmd {
                        pty::PtyMsg::Spawn {
                            id,
                            cwd,
                            cols,
                            rows,
                        } => {
                            hub.spawn(&id, &cwd, cols, rows, out_tx.clone());
                            spawned.push(id);
                        }
                        pty::PtyMsg::Write { id, data } => hub.write(&id, &data),
                        pty::PtyMsg::Resize { id, cols, rows } => hub.resize(&id, cols, rows),
                        pty::PtyMsg::Kill { id } => {
                            hub.kill(&id);
                            spawned.retain(|x| x != &id);
                        }
                    }
                }
            }
            Message::Close(_) => break,
            _ => {}
        }
    }
    for id in spawned {
        hub.kill(&id);
    }
    send_task.abort();
}

async fn serve_asset(Query(q): Query<PathQuery>) -> impl IntoResponse {
    let path = PathBuf::from(&q.path);
    let content_type = content_type_for_path(&path);

    match tokio::fs::read(&path).await {
        Ok(data) => (
            StatusCode::OK,
            [(header::CONTENT_TYPE, content_type)],
            Body::from(data),
        )
            .into_response(),
        Err(e) => (
            StatusCode::NOT_FOUND,
            [(header::CONTENT_TYPE, "application/json")],
            Body::from(format!("{{\"error\":\"{}\"}}", e)),
        )
            .into_response(),
    }
}

fn content_type_for_path(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()) {
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("svg") => "image/svg+xml",
        Some("bmp") => "image/bmp",
        Some("ico") => "image/x-icon",
        Some("heic") => "image/heic",
        Some("mp4") => "video/mp4",
        Some("mkv") => "video/x-matroska",
        Some("avi") => "video/x-msvideo",
        Some("mov") => "video/quicktime",
        Some("webm") => "video/webm",
        Some("flv") => "video/x-flv",
        Some("wmv") => "video/x-ms-wmv",
        Some("mp3") => "audio/mpeg",
        Some("flac") => "audio/flac",
        Some("wav") => "audio/wav",
        Some("ogg") => "audio/ogg",
        Some("m4a") => "audio/mp4",
        Some("aac") => "audio/aac",
        Some("pdf") => "application/pdf",
        Some("html") | Some("htm") => "text/html",
        Some("css") => "text/css",
        Some("js") | Some("mjs") => "application/javascript",
        Some("json") => "application/json",
        Some("xml") => "application/xml",
        Some("txt") | Some("md") | Some("log") => "text/plain",
        _ => "application/octet-stream",
    }
}

// ── WebSocket ──────────────────────────────────────────────────────────────

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
enum WsClientMsg {
    Watch { path: String },
    Unwatch { path: String },
    Cancel { op: String },
    Ping,
}

async fn ws_handler(ws: WebSocketUpgrade, State(state): State<AppState>) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_socket(socket, state))
}

async fn handle_socket(socket: WebSocket, state: AppState) {
    let (mut sender, mut receiver) = socket.split();

    let mut events_rx = state.events.subscribe();
    let send_task = tokio::spawn(async move {
        while let Ok(msg) = events_rx.recv().await {
            if sender.send(Message::Text(msg.into())).await.is_err() {
                break;
            }
        }
    });

    while let Some(Ok(msg)) = receiver.next().await {
        match msg {
            Message::Text(text) => {
                let parsed: Result<WsClientMsg, _> = serde_json::from_str(&text);
                match parsed {
                    Ok(WsClientMsg::Watch { path }) => state.watch.watch(&path).await,
                    Ok(WsClientMsg::Unwatch { path }) => state.watch.unwatch(&path).await,
                    Ok(WsClientMsg::Cancel { op }) => {
                        state.cancels.lock().unwrap().insert(op);
                    }
                    Ok(WsClientMsg::Ping) | Err(_) => {}
                }
            }
            Message::Close(_) => break,
            _ => {}
        }
    }

    send_task.abort();
}

// ── Desktop shell integration ──────────────────────────────────────────────
//
// The desktop shell (`app/`, Tauri) supervises this process:
//   * stdout lines prefixed with `fleetfile: ` are lifecycle events;
//   * `GET /api/health` proves the port belongs to FleetFile (never load a
//     foreign page);
//   * `/api/desktop/alive` feeds the renderer watchdog.

/// UI file count, published by `/api/health` so the shell can tell an empty
/// `--web-dir` from a real one.
static ASSET_FILES: OnceLock<usize> = OnceLock::new();

fn asset_files() -> usize {
    ASSET_FILES.get().copied().unwrap_or(0)
}

fn count_asset_files(dir: &Path) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut count = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => count += count_asset_files(&path),
            Ok(kind) if kind.is_file() => count += 1,
            _ => {}
        }
    }
    count
}

async fn health() -> Json<serde_json::Value> {
    Json(json!({
        "ok": true,
        "name": "fleetfile",
        "version": env!("CARGO_PKG_VERSION"),
        "assets": { "source": "disk", "files": asset_files() },
    }))
}

/// BCP-47 tags are short; anything longer is not a locale we can use.
const MAX_LANG_LEN: usize = 35;
/// Keep the beat map bounded: only desktop pages beat, and a stray caller must
/// not be able to grow it.
const MAX_CLIENTS: usize = 16;

#[derive(Deserialize)]
struct AliveQuery {
    client: Option<String>,
    /// The page's UI language (`localStorage["fleetfile:lang"]` or
    /// `navigator.language`).
    lang: Option<String>,
}

fn alive_client(query: &AliveQuery) -> String {
    query
        .client
        .clone()
        .filter(|client| !client.is_empty())
        .unwrap_or_else(|| "main".to_string())
}

/// Keep only a plausible BCP-47 tag; anything else is ignored by the shell.
fn lang_tag(value: Option<&str>) -> Option<String> {
    let value = value?.trim();
    if value.is_empty() || value.len() > MAX_LANG_LEN {
        return None;
    }
    if !value
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return None;
    }
    Some(value.to_string())
}

/// Renderer heartbeat: the shell injects a 1 Hz POST from the main window and
/// rebuilds the window when the age stops advancing.
async fn desktop_alive_post(
    State(state): State<AppState>,
    Query(query): Query<AliveQuery>,
) -> Json<serde_json::Value> {
    let client = alive_client(&query);
    if let Ok(mut beats) = state.heartbeats.lock() {
        if beats.len() >= MAX_CLIENTS && !beats.contains_key(&client) {
            beats.clear();
        }
        beats.insert(
            client.clone(),
            Beat {
                at: Instant::now(),
                lang: lang_tag(query.lang.as_deref()),
            },
        );
    }
    Json(json!({ "client": client, "alive": true, "ageMs": 0 }))
}

async fn desktop_alive(
    State(state): State<AppState>,
    Query(query): Query<AliveQuery>,
) -> Json<serde_json::Value> {
    let client = alive_client(&query);
    let age = state.heartbeats.lock().ok().and_then(|beats| {
        beats
            .get(&client)
            .map(|beat| beat.at.elapsed().as_millis() as u64)
    });
    Json(json!({ "client": client, "alive": age.is_some(), "ageMs": age }))
}

/// `GET /api/desktop/running`: work the desktop shell would interrupt by
/// quitting.
///
/// Closing the main window quits FleetFile, but a running terminal session or a
/// file operation (copy/move/compress/extract/hash/compare/duplicates) should
/// not disappear silently, so the shell asks first. The response only lists
/// session ids, a counter and the page language: no paths, no content.
async fn desktop_running(State(state): State<AppState>) -> Json<serde_json::Value> {
    let lang = state
        .heartbeats
        .lock()
        .ok()
        .and_then(|beats| beats.get("main").and_then(|beat| beat.lang.clone()));
    Json(json!({
        "sessions": state.pty_hub.session_ids(),
        "operations": state.ops.load(Ordering::SeqCst),
        "lang": lang,
    }))
}

// ── Main ───────────────────────────────────────────────────────────────────

/// Lifecycle event prefix consumed by the desktop shell.
const EVENT_PREFIX: &str = "fleetfile: ";
const DEFAULT_PORT: u16 = 3380;

fn event(line: impl std::fmt::Display) {
    println!("{EVENT_PREFIX}{line}");
}

struct Options {
    hostname: String,
    port: u16,
    web_dir: PathBuf,
    data_dir: Option<PathBuf>,
    exit_on_stdin_eof: bool,
}

fn usage() -> String {
    format!(
        "FleetFile {version}

用法: fleetfile [选项]

选项:
  --hostname <addr>      监听地址（默认 127.0.0.1）
  --port <port>          监听端口（默认 $FLEETFILE_PORT 或 {DEFAULT_PORT}）
  --web-dir <path>       Web UI 目录（默认 $FLEETFILE_WEB_DIR 或 web/dist）
  --data-dir <path>      偏好数据库目录（默认 $FLEETFILE_DATA_DIR 或 ~/.fleetfile）
  --exit-on-stdin-eof    stdin 关闭时优雅退出（桌面壳用）
  -h, --help             显示帮助
  -V, --version          显示版本",
        version = env!("CARGO_PKG_VERSION")
    )
}

/// `Ok(None)` means `--help`/`--version` already printed and the process
/// should exit successfully.
fn parse_options() -> Result<Option<Options>, String> {
    let mut hostname = String::from("127.0.0.1");
    let mut port = std::env::var("FLEETFILE_PORT")
        .ok()
        .and_then(|raw| raw.parse::<u16>().ok())
        .unwrap_or(DEFAULT_PORT);
    let mut web_dir = std::env::var("FLEETFILE_WEB_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("web/dist"));
    let mut data_dir: Option<PathBuf> = None;
    let mut exit_on_stdin_eof = false;

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = |name: &str| -> Result<String, String> {
            args.next().ok_or_else(|| format!("{name} 缺少参数值"))
        };
        match arg.as_str() {
            "--hostname" => hostname = value("--hostname")?,
            "--port" => {
                let raw = value("--port")?;
                port = raw
                    .parse()
                    .map_err(|_| format!("端口非法：{raw}（需要 0-65535 的整数）"))?;
            }
            "--web-dir" => web_dir = PathBuf::from(value("--web-dir")?),
            "--data-dir" => data_dir = Some(PathBuf::from(value("--data-dir")?)),
            "--exit-on-stdin-eof" => exit_on_stdin_eof = true,
            "-h" | "--help" => {
                print!("{}", usage());
                return Ok(None);
            }
            "-V" | "--version" => {
                println!("{}", env!("CARGO_PKG_VERSION"));
                return Ok(None);
            }
            other => return Err(format!("未知参数：{other}")),
        }
    }

    Ok(Some(Options {
        hostname,
        port,
        web_dir,
        data_dir,
        exit_on_stdin_eof,
    }))
}

fn resolve_addr(hostname: &str, port: u16) -> Result<SocketAddr, String> {
    if let Ok(ip) = hostname.parse::<std::net::IpAddr>() {
        return Ok(SocketAddr::new(ip, port));
    }
    use std::net::ToSocketAddrs;
    (hostname, port)
        .to_socket_addrs()
        .map_err(|error| error.to_string())?
        .next()
        .ok_or_else(|| "无法解析监听地址".to_string())
}

/// The shell keeps our stdin open; EOF means the shell exited (including a
/// crash), so we shut down instead of leaking a detached server.
fn spawn_stdin_watch(tx: tokio::sync::oneshot::Sender<()>) {
    std::thread::spawn(move || {
        let mut buffer = [0u8; 256];
        let mut stdin = std::io::stdin();
        loop {
            match stdin.read(&mut buffer) {
                Ok(0) => break,
                Ok(_) => continue,
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => break,
            }
        }
        let _ = tx.send(());
    });
}

#[tokio::main]
async fn main() {
    let options = match parse_options() {
        Ok(Some(options)) => options,
        Ok(None) => return,
        Err(error) => {
            eprintln!("{error}\n\n{}", usage());
            std::process::exit(2);
        }
    };

    if let Some(dir) = options.data_dir.as_ref() {
        // Preferences follow the shell's app-data directory.
        std::env::set_var("FLEETFILE_DATA_DIR", dir);
    }

    let static_dir = options.web_dir.clone();
    let _ = ASSET_FILES.set(count_asset_files(&static_dir));
    event(format!(
        "assets source=disk files={} dir={}",
        asset_files(),
        static_dir.display()
    ));

    let (events, _) = tokio::sync::broadcast::channel::<String>(512);
    let prefs = settings::SettingsStore::new(&settings::default_preferences_path())
        .await
        .expect("failed to open preferences database");
    let state = AppState {
        events: events.clone(),
        watch: Arc::new(WatchHub::new(events)),
        cancels: Arc::new(Mutex::new(HashSet::new())),
        op_counter: Arc::new(AtomicU64::new(0)),
        pty_hub: pty::PtyHub::default(),
        prefs: Arc::new(prefs),
        heartbeats: Arc::new(Mutex::new(HashMap::new())),
        ops: Arc::new(AtomicUsize::new(0)),
        thumbs: Arc::new(tokio::sync::Semaphore::new(thumbnail_permits())),
    };

    let api = Router::new()
        .route("/health", get(health))
        .route(
            "/desktop/alive",
            get(desktop_alive).post(desktop_alive_post),
        )
        .route("/desktop/running", get(desktop_running))
        .route("/read-dir", get(read_dir))
        .route("/drives", get(list_drives))
        .route("/user-dirs", get(user_dirs))
        .route("/properties", get(get_properties))
        .route("/search", get(search_files))
        .route("/thumbnail", get(thumbnail))
        .route("/templates", get(list_templates))
        .route("/archive-info", get(archive_info))
        .route("/7z-status", get(sevenz_status))
        .route("/preferences", get(get_preferences))
        .route(
            "/preferences/folder-view",
            put(put_folder_view).delete(delete_folder_view),
        )
        .route(
            "/preferences/folder-color",
            put(put_folder_color).delete(delete_folder_color),
        )
        .route("/hash", get(hash_file))
        .route("/office-text", get(office_text))
        .route("/compress", post(compress_files))
        .route("/extract", post(extract_archive))
        .route("/folder-compare", post(folder_compare))
        .route("/duplicates", post(duplicates))
        .route("/pty", get(pty_ws_handler))
        .route("/trash", get(list_trash))
        .route("/trash/restore", post(restore_trash))
        .route("/trash/restore-by-path", post(restore_trash_by_path))
        .route("/trash/delete", post(purge_trash))
        .route("/trash/empty", post(empty_trash))
        .route("/copy", post(copy_entry))
        .route("/move", post(move_entry))
        .route("/rename", post(rename_entry))
        .route("/bulk-rename", post(bulk_rename))
        .route("/write-text", post(write_text))
        .route("/delete", post(delete_entry))
        .route("/create-file", post(create_file))
        .route("/create-dir", post(create_dir))
        .route("/check-conflicts", post(check_conflicts))
        .route("/rename-destination", post(get_rename_destination))
        .route("/text-file", get(read_text_file))
        .route("/ws", get(ws_handler))
        .route("/asset", get(serve_asset))
        .with_state(state);

    let app = Router::new().nest("/api", api).fallback_service(
        ServeDir::new(&static_dir).not_found_service(ServeFile::new(format!(
            "{}/index.html",
            static_dir.display()
        ))),
    );

    let addr = match resolve_addr(&options.hostname, options.port) {
        Ok(addr) => addr,
        Err(error) => {
            event(format!(
                "bind-failed addr={}:{} kind=invalid-host",
                options.hostname, options.port
            ));
            eprintln!("监听地址非法：{error}");
            std::process::exit(1);
        }
    };

    let listener = match tokio::net::TcpListener::bind(addr).await {
        Ok(listener) => listener,
        Err(error) => {
            let kind = if error.kind() == std::io::ErrorKind::PermissionDenied {
                "permission-denied"
            } else {
                "address-in-use"
            };
            event(format!("bind-failed addr={addr} kind={kind}"));
            eprintln!("无法监听 {addr}：{error}");
            std::process::exit(1);
        }
    };

    event(format!("listening addr={addr}"));

    let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel::<()>();
    // The sender must outlive the serve loop: dropping it resolves the
    // graceful-shutdown future immediately.
    let _shutdown_tx = if options.exit_on_stdin_eof {
        spawn_stdin_watch(shutdown_tx);
        None
    } else {
        Some(shutdown_tx)
    };

    axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            let _ = shutdown_rx.await;
        })
        .await
        .expect("server error");

    event("shutdown");
}
