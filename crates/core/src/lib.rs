mod bulk;
mod compare;
mod compress;
mod drives;
mod filetype;
mod hash;
mod office;
mod ops;
mod rar;
mod sevenz;
mod templates;
mod thumb;

pub use bulk::{bulk_rename, BulkRenameResult, BulkRenameRules, CounterOpts};
pub use compare::{find_duplicates, folder_compare, CompareEntry, DuplicateGroup};
pub use compress::{
    compress_files, compress_files_with_progress, extract_archive, extract_archive_with_progress,
    list_archive, ArchiveEntryInfo,
};
pub use drives::{list_drives, DriveInfo};
pub use hash::{hash_file, HashInfo};
pub use office::{office_text, OfficeText};
pub use ops::{
    check_conflicts, copy_entry, copy_entry_with_progress, create_dir, create_file, delete_entry,
    empty_trash, generate_rename_destination, get_properties, list_trash, move_entry,
    move_entry_with_progress, purge_trash_item, read_text_file, rename_entry, restore_trash_item,
    restore_trash_item_by_original, search_files, write_text_file, ConflictInfo, FileInfo,
    FileProperties, ProgressFn, TextFile, TrashItemInfo,
};
pub use rar::{compress_rar_with_progress, extract_rar_with_progress, list_rar};
pub use sevenz::{compress_7z_with_progress, extract_7z_with_progress, list_7z};
pub use templates::{list_templates, FileTemplate};
pub use thumb::{
    make_thumbnail, make_thumbnail_cached, thumbnail_cache_dir, thumbnail_etag, Thumbnail,
};

/// Owned progress callback: `false` aborts the running operation. Used where a
/// caller must hand the callback into `'static` storage (the RAR extraction
/// writer and the WebSocket relay bridge).
pub type ProgressBox = Box<dyn FnMut(u64, u64) -> bool + Send>;

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct Entry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: Option<u64>,
    pub modified: Option<u64>,
    pub file_type: &'static str,
}

#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("image error: {0}")]
    Image(#[from] image::ImageError),
    #[error("operation cancelled")]
    Cancelled,
}

/// Read a directory, returning entries sorted directories-first, then by name.
pub fn read_dir(path: &str) -> Result<Vec<Entry>, CoreError> {
    let expanded = expand_tilde(path);
    let mut entries = Vec::new();
    for item in std::fs::read_dir(&expanded)? {
        let item = item?;
        let meta = item.metadata()?;
        let name = item.file_name().to_string_lossy().into_owned();
        let is_dir = meta.is_dir();
        entries.push(Entry {
            name: name.clone(),
            path: item.path().to_string_lossy().into_owned(),
            is_dir,
            size: if is_dir { None } else { Some(meta.len()) },
            modified: meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs()),
            file_type: if is_dir {
                "directory"
            } else {
                filetype::get_file_type(&name)
            },
        });
    }
    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(entries)
}

pub fn expand_tilde(path: &str) -> String {
    if path == "~" || path.starts_with("~/") || path.starts_with("~\\") {
        if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
            return format!("{}{}", home.to_string_lossy(), &path[1..]);
        }
    }
    path.to_string()
}

#[derive(Debug, Clone, Serialize)]
pub struct UserDirs {
    pub home: String,
    pub desktop: String,
    pub documents: String,
    pub downloads: String,
    pub pictures: String,
}

pub fn user_dirs() -> Result<UserDirs, CoreError> {
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .map_err(|_| std::io::Error::new(std::io::ErrorKind::NotFound, "no home dir"))?;
    let configured = read_user_dirs_config(&home);
    let pick = |key: &str, fallback: &str| -> String {
        // 优先级：环境变量（兼容手动 export）> ~/.config/user-dirs.dirs > 英文默认名
        let env = std::env::var(key).ok().filter(|v| !v.is_empty());
        let cfg = configured.get(key).cloned();
        let candidates: Vec<String> = env
            .into_iter()
            .chain(cfg)
            .chain(std::iter::once(format!("{}/{}", home, fallback)))
            .collect();
        // 配置里指向的目录可能还没创建（XDG 只写配置不建目录），
        // 所以优先返回真实存在的那一个，否则退回默认值。
        candidates
            .iter()
            .find(|p| std::path::Path::new(p).is_dir())
            .cloned()
            .unwrap_or_else(|| candidates.last().cloned().unwrap_or_default())
    };
    Ok(UserDirs {
        home: home.clone(),
        desktop: pick("XDG_DESKTOP_DIR", "Desktop"),
        documents: pick("XDG_DOCUMENTS_DIR", "Documents"),
        downloads: pick("XDG_DOWNLOAD_DIR", "Downloads"),
        pictures: pick("XDG_PICTURES_DIR", "Pictures"),
    })
}

/// 读取 XDG 用户目录配置（`user-dirs.dirs`），键值形如
/// `XDG_DOWNLOAD_DIR="$HOME/下载"`。文件不存在时返回空表（Windows/macOS 上即如此）。
fn read_user_dirs_config(home: &str) -> std::collections::HashMap<String, String> {
    let config_home = std::env::var("XDG_CONFIG_HOME")
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| format!("{}/.config", home));
    let path = format!("{}/user-dirs.dirs", config_home);
    match std::fs::read_to_string(path) {
        Ok(content) => parse_user_dirs(&content, home),
        Err(_) => Default::default(),
    }
}

fn parse_user_dirs(content: &str, home: &str) -> std::collections::HashMap<String, String> {
    let mut map = std::collections::HashMap::new();
    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = unquote_xdg_value(value.trim(), home);
        if !value.is_empty() {
            map.insert(key.trim().to_string(), value);
        }
    }
    map
}

/// 处理 `"$HOME/下载"` 这类值：去掉引号、展开 `$HOME`、还原反斜杠转义。
fn unquote_xdg_value(raw: &str, home: &str) -> String {
    let inner = raw
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or(raw);
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                if let Some(next) = chars.next() {
                    out.push(next);
                }
            }
            '$' => {
                let var: String = chars
                    .clone()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                if var == "HOME" || var == "home" {
                    for _ in 0..var.len() {
                        chars.next();
                    }
                    out.push_str(home);
                } else {
                    out.push('$');
                }
            }
            '~' if out.is_empty() => out.push_str(home),
            _ => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_current_dir() {
        let entries = read_dir(".").unwrap();
        assert!(!entries.is_empty());
    }

    #[test]
    fn parses_localized_xdg_user_dirs() {
        let cfg = "# comment\nXDG_DOWNLOAD_DIR=\"$HOME/下载\"\nXDG_DESKTOP_DIR=\"$HOME/桌面\"\nXDG_DOCUMENTS_DIR=\"/data/docs\"\nXDG_PICTURES_DIR=\"$HOME/My\\ Pictures\"\n";
        let map = parse_user_dirs(cfg, "/home/u");
        assert_eq!(map.get("XDG_DOWNLOAD_DIR").unwrap(), "/home/u/下载");
        assert_eq!(map.get("XDG_DESKTOP_DIR").unwrap(), "/home/u/桌面");
        assert_eq!(map.get("XDG_DOCUMENTS_DIR").unwrap(), "/data/docs");
        assert_eq!(map.get("XDG_PICTURES_DIR").unwrap(), "/home/u/My Pictures");
    }

    #[test]
    fn detects_file_types() {
        assert_eq!(filetype::get_file_type("a.rs"), "code");
        assert_eq!(filetype::get_file_type("a.png"), "image");
        assert_eq!(filetype::get_file_type("noext"), "file");
    }
}
