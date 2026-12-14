use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::CoreError;

/// Bumped whenever the thumbnail pipeline changes (resize algorithm, encoder),
/// so old cache files are simply ignored instead of being served.
const THUMB_VERSION: &str = "v1";

/// A generated (or cached) thumbnail plus the metadata the HTTP layer needs to
/// answer `If-None-Match` without touching the image at all.
pub struct Thumbnail {
    pub bytes: Vec<u8>,
    /// Strong validator: path + size + mtime + length.
    pub etag: String,
    pub cache_hit: bool,
}

fn open_reader(
    path: &str,
) -> Result<image::io::Reader<std::io::BufReader<std::fs::File>>, CoreError> {
    let invalid = |e: std::io::Error| {
        CoreError::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            e.to_string(),
        ))
    };
    image::io::Reader::open(path)
        .map_err(invalid)?
        .with_guessed_format()
        .map_err(invalid)
}

/// Generate a square PNG thumbnail for an image file, preserving aspect ratio
/// (thumbnail fits inside `size`x`size`). Returns encoded PNG bytes.
pub fn make_thumbnail(path: &str, size: u32) -> Result<Vec<u8>, CoreError> {
    let size = size.clamp(32, 512);
    // Guard against pathological image dimensions before decoding.
    let dims = open_reader(path)?.into_dimensions().map_err(|e| {
        CoreError::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            e.to_string(),
        ))
    })?;
    if dims.0.saturating_mul(dims.1) > 40_000_000 {
        return Err(CoreError::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "image too large to thumbnail",
        )));
    }
    // Re-open for decoding (`into_dimensions` consumed the reader).
    let img = open_reader(path)?.decode()?;
    let thumb = img.thumbnail(size, size);
    let mut buf: Vec<u8> = Vec::new();
    {
        let mut cursor = Cursor::new(&mut buf);
        thumb.write_to(&mut cursor, image::ImageFormat::Png)?;
    }
    Ok(buf)
}

/// `(mtime_nanos, len)` of the source file — changes whenever the file does.
fn source_stamp(path: &str) -> Option<(u128, u64)> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() {
        return None;
    }
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    Some((mtime, meta.len()))
}

/// Cache key / ETag for one (path, size) pair. Cheap: only stats the file.
pub fn thumbnail_etag(path: &str, size: u32) -> Option<String> {
    let (mtime, len) = source_stamp(path)?;
    let size = size.clamp(32, 512);
    let mut hasher = <sha2::Sha256 as sha2::Digest>::new();
    sha2::Digest::update(&mut hasher, path.as_bytes());
    sha2::Digest::update(&mut hasher, [0u8]);
    sha2::Digest::update(&mut hasher, size.to_le_bytes());
    sha2::Digest::update(&mut hasher, mtime.to_le_bytes());
    sha2::Digest::update(&mut hasher, len.to_le_bytes());
    sha2::Digest::update(&mut hasher, THUMB_VERSION.as_bytes());
    Some(hex::encode(sha2::Digest::finalize(hasher))[..32].to_string())
}

/// Thumbnail cache directory: `$XDG_CACHE_HOME/fleetfile/thumbnails` on Linux,
/// `~/Library/Caches/...` on macOS, `%LOCALAPPDATA%\fleetfile\thumbnails` on
/// Windows. `None` when no cache location can be determined (thumbnails are
/// then generated on every request, as before).
pub fn thumbnail_cache_dir() -> Option<PathBuf> {
    let base = if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library").join("Caches"))
    } else if cfg!(target_os = "windows") {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
    }?;
    Some(base.join("fleetfile").join("thumbnails"))
}

static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// Cached variant of [`make_thumbnail`]: returns the on-disk cache entry when
/// one exists for the current file stamp, otherwise decodes once and stores it.
///
/// Disk cache layout is flat (`<etag>.png`), so a file edit simply produces a
/// new key and the stale entry is ignored (and eventually overwritten by the
/// OS cache eviction / manual cleanup).
pub fn make_thumbnail_cached(path: &str, size: u32) -> Result<Thumbnail, CoreError> {
    let etag = thumbnail_etag(path, size).ok_or_else(|| {
        CoreError::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "not a thumbnailable file",
        ))
    })?;

    let cache_file = thumbnail_cache_dir().map(|dir| dir.join(format!("{etag}.png")));

    if let Some(file) = cache_file.as_deref() {
        if let Ok(bytes) = std::fs::read(file) {
            if !bytes.is_empty() {
                // Touch the entry so simple mtime-based cleanup keeps hot files.
                let _ = filetime_touch(file);
                return Ok(Thumbnail {
                    bytes,
                    etag,
                    cache_hit: true,
                });
            }
        }
    }

    let bytes = make_thumbnail(path, size)?;

    if let Some(file) = cache_file.as_deref() {
        write_atomic(file, &bytes);
    }

    Ok(Thumbnail {
        bytes,
        etag,
        cache_hit: false,
    })
}

fn filetime_touch(path: &Path) -> std::io::Result<()> {
    let file = std::fs::OpenOptions::new().write(true).open(path)?;
    file.set_modified(std::time::SystemTime::now())
}

/// Write via a unique temp file + rename so concurrent readers never see a
/// half-written thumbnail.
fn write_atomic(path: &Path, bytes: &[u8]) {
    let Some(dir) = path.parent() else { return };
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    let tmp = dir.join(format!(
        ".tmp-{}-{}",
        std::process::id(),
        TMP_SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    if std::fs::write(&tmp, bytes).is_ok() && std::fs::rename(&tmp, path).is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cache_test_dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("fleetfile_thumb_{}_{}", tag, std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn thumbnails_a_png() {
        // 1x1 red PNG
        let img = image::RgbaImage::from_pixel(4, 4, image::Rgba([255u8, 0, 0, 255]));
        let dir = cache_test_dir("png");
        let p = dir.join("dot.png");
        img.save(&p).unwrap();
        let bytes = make_thumbnail(p.to_str().unwrap(), 64).unwrap();
        assert!(!bytes.is_empty());
        let decoded = image::load_from_memory(&bytes).unwrap();
        assert_eq!(decoded.width(), 64); // thumbnail normalizes to the target box
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn cache_dir_and_etag_track_the_source_file() {
        let dir = cache_test_dir("etag");
        let p = dir.join("dot.png");
        let img = image::RgbaImage::from_pixel(8, 8, image::Rgba([0u8, 255, 0, 255]));
        img.save(&p).unwrap();
        let path = p.to_str().unwrap().to_string();

        let etag = thumbnail_etag(&path, 128).unwrap();
        assert_eq!(etag.len(), 32);
        // Same file + size -> same key; different size -> different key.
        assert_eq!(thumbnail_etag(&path, 128).unwrap(), etag);
        assert_ne!(thumbnail_etag(&path, 256).unwrap(), etag);

        // Different content (new mtime/len) -> different key.
        let bigger = image::RgbaImage::from_pixel(64, 64, image::Rgba([0u8, 0, 255, 255]));
        bigger.save(&p).unwrap();
        assert_ne!(thumbnail_etag(&path, 128).unwrap(), etag);

        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn cached_thumbnail_hits_the_cache_on_second_call() {
        let dir = cache_test_dir("hit");
        let p = dir.join("dot.png");
        let img = image::RgbaImage::from_pixel(16, 16, image::Rgba([9u8, 9, 9, 255]));
        img.save(&p).unwrap();
        let path = p.to_str().unwrap().to_string();

        let first = make_thumbnail_cached(&path, 128).unwrap();
        assert!(!first.cache_hit);
        let second = make_thumbnail_cached(&path, 128).unwrap();
        assert!(second.cache_hit);
        assert_eq!(first.bytes, second.bytes);
        assert_eq!(first.etag, second.etag);

        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn non_files_have_no_etag() {
        assert!(thumbnail_etag("/definitely/not/here.png", 128).is_none());
        assert!(thumbnail_etag(std::env::temp_dir().to_str().unwrap(), 128).is_none());
    }
}
