//! 桌面壳配置：应用数据目录、稳定端口、`fleetfile` 定位、Web UI 目录与健康确认。
//!
//! 端口是稳定 origin 的一部分：webview 的 localStorage、cookie 和缓存都以
//! `http://127.0.0.1:<port>` 为键，因此这里不在冲突时随机换端口。

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

use tauri::{AppHandle, Manager};

use crate::i18n::Lang;
use crate::prefs::Prefs;

/// 桌面壳默认端口（与 fleetfile 独立运行的默认值一致）。
pub const DEFAULT_PORT: u16 = 3380;
/// 健康响应的归属标识。
const SERVICE_NAME: &str = "fleetfile";
/// 单次健康请求的超时。
const HEALTH_TIMEOUT: Duration = Duration::from_millis(600);

#[derive(Debug, Clone)]
pub struct AppConfig {
    /// 桌面壳自己的数据目录（`desktop.toml`、日志）。
    pub data_root: PathBuf,
    /// 传给 fleetfile 的偏好数据库目录。
    pub data_dir: PathBuf,
    /// 传给 fleetfile 的 Web UI 目录。
    pub web_dir: PathBuf,
    /// 传给 fleetfile 的监听端口。
    pub port: u16,
    /// 仅 debug：直接加载外部 URL（Vite），跳过 spawn 与监督。
    pub dev_url: Option<String>,
    /// 子进程意外退出时是否自动重启。
    pub restart_on_failure: bool,
}

impl AppConfig {
    pub fn resolve(app: &AppHandle, prefs: &Prefs, lang: Lang) -> Result<Self, String> {
        let data_root = app
            .path()
            .app_data_dir()
            .map_err(|error| lang.data_dir_failed(&error.to_string()))?;
        std::fs::create_dir_all(&data_root).map_err(|error| {
            lang.create_data_dir_failed(&data_root.display().to_string(), &error.to_string())
        })?;
        let data_dir = data_root.join("data");
        std::fs::create_dir_all(&data_dir).map_err(|error| {
            lang.create_data_dir_failed(&data_dir.display().to_string(), &error.to_string())
        })?;

        let resource_dir = app.path().resource_dir().ok();
        let web_dir = locate_web_dir(resource_dir.as_deref(), lang)?;
        let web_dir = std::fs::canonicalize(&web_dir).unwrap_or(web_dir);

        Ok(Self {
            data_root,
            data_dir,
            web_dir,
            port: prefs.port(),
            dev_url: dev_url(),
            restart_on_failure: true,
        })
    }

    pub fn log_path(&self) -> PathBuf {
        self.data_root.join("fleetfile.log")
    }
}

/// 仅 debug 构建支持 UI 热更新入口。
fn dev_url() -> Option<String> {
    if !cfg!(debug_assertions) {
        return None;
    }
    std::env::var("FLEETFILE_DESKTOP_URL")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

/// 定位 `fleetfile` 可执行文件。
///
/// 发布构建只查应用同目录和 Tauri 资源目录，绝不查 `PATH`；调试构建额外查仓库
/// `target/{debug,release}` 与 `PATH`，方便 `cargo tauri dev`。
pub fn locate_fleetfile(resource_dir: Option<&Path>, lang: Lang) -> Result<PathBuf, String> {
    let exe = std::env::current_exe().ok();
    let path_dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|value| std::env::split_paths(&value).collect())
        .unwrap_or_default();
    locate_in(
        exe.as_deref(),
        resource_dir,
        cfg!(debug_assertions),
        &path_dirs,
        lang,
    )
}

fn locate_in(
    exe: Option<&Path>,
    resource_dir: Option<&Path>,
    dev: bool,
    path_dirs: &[PathBuf],
    lang: Lang,
) -> Result<PathBuf, String> {
    let names = executable_names();
    let mut tried: Vec<String> = Vec::new();
    let mut seen: Vec<PathBuf> = Vec::new();

    if let Some(dir) = exe.and_then(Path::parent) {
        if let Some(found) = find_in(dir, &names, &mut tried, &mut seen) {
            return Ok(found);
        }
    }

    if let Some(dir) = resource_dir {
        if let Some(found) = find_in(dir, &names, &mut tried, &mut seen) {
            return Ok(found);
        }
    }

    if dev {
        if let Some(dir) = exe.and_then(Path::parent) {
            // app/target/<profile>/FleetFileApp → 仓库根 target/<profile>/fleetfile
            for profile in ["debug", "release"] {
                let candidate = dir
                    .join("..")
                    .join("..")
                    .join("..")
                    .join("target")
                    .join(profile);
                if let Some(found) = find_in(&candidate, &names, &mut tried, &mut seen) {
                    return Ok(found);
                }
            }
        }
        for dir in path_dirs {
            if let Some(found) = find_in(dir, &names, &mut tried, &mut seen) {
                return Ok(found);
            }
        }
        tried.push(lang.path_entry().to_string());
    }

    Err(lang.binary_not_found(&tried.join("\n  - ")))
}

fn find_in(
    dir: &Path,
    names: &[&'static str],
    tried: &mut Vec<String>,
    seen: &mut Vec<PathBuf>,
) -> Option<PathBuf> {
    for name in names {
        let candidate = dir.join(name);
        if seen.iter().any(|item| item == &candidate) {
            continue;
        }
        if candidate.is_file() {
            return Some(std::fs::canonicalize(&candidate).unwrap_or(candidate));
        }
        seen.push(candidate.clone());
        tried.push(candidate.display().to_string());
    }
    None
}

fn executable_names() -> [&'static str; 2] {
    if cfg!(windows) {
        ["fleetfile.exe", "fleetfile"]
    } else {
        ["fleetfile", "fleetfile.exe"]
    }
}

/// 定位内置 Web UI 目录（`index.html` 所在目录）。
pub fn locate_web_dir(resource_dir: Option<&Path>, lang: Lang) -> Result<PathBuf, String> {
    let explicit = std::env::var("FLEETFILE_DESKTOP_WEB_DIR")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .map(PathBuf::from);
    locate_web_in(
        exe_dir().as_deref(),
        resource_dir,
        cfg!(debug_assertions),
        explicit,
        lang,
    )
}

fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
}

fn locate_web_in(
    exe_dir: Option<&Path>,
    resource_dir: Option<&Path>,
    dev: bool,
    explicit: Option<PathBuf>,
    lang: Lang,
) -> Result<PathBuf, String> {
    let mut tried: Vec<String> = Vec::new();
    let mut candidates: Vec<PathBuf> = Vec::new();

    if let Some(dir) = explicit {
        candidates.push(dir);
    }
    if dev {
        if let Some(dir) = exe_dir {
            // app/target/<profile>/ → 仓库根 web/dist
            candidates.push(
                dir.join("..")
                    .join("..")
                    .join("..")
                    .join("web")
                    .join("dist"),
            );
        }
        candidates.push(PathBuf::from("web/dist"));
    }
    if let Some(dir) = resource_dir {
        candidates.push(dir.join("web"));
    }

    for candidate in candidates {
        let index = candidate.join("index.html");
        if index.is_file() {
            return Ok(candidate);
        }
        tried.push(index.display().to_string());
    }

    Err(lang.web_dir_missing(&tried.join("\n  - ")))
}

/// 健康检查结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Health {
    /// 确认是 fleetfile；`files` 为内置 UI 文件数。
    Ready { files: usize },
    /// 连接失败或超时：子进程可能仍在启动。
    Unreachable,
    /// 有 HTTP 响应，但不是 fleetfile（端口被其他程序占用）。
    Foreign { detail: String },
}

/// 对回环地址做一次原始 HTTP 健康检查。
pub fn check_health(addr: &str, lang: Lang) -> Health {
    let Ok(addr) = addr.parse::<SocketAddr>() else {
        return Health::Foreign {
            detail: lang.invalid_listen_addr(addr),
        };
    };
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, HEALTH_TIMEOUT) else {
        return Health::Unreachable;
    };
    let _ = stream.set_read_timeout(Some(HEALTH_TIMEOUT));
    let _ = stream.set_write_timeout(Some(HEALTH_TIMEOUT));

    let request = format!("GET /api/health HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n");
    if stream.write_all(request.as_bytes()).is_err() {
        return Health::Unreachable;
    }

    let mut response = Vec::new();
    // A slow/busy server is not a foreign server. Only a complete HTTP response
    // containing another app's health body is foreign; I/O errors/timeouts stay
    // retryable until the startup deadline.
    if stream.read_to_end(&mut response).is_err() {
        return Health::Unreachable;
    }
    let text = String::from_utf8_lossy(&response);
    let Some((head, body)) = text.split_once("\r\n\r\n") else {
        return Health::Unreachable;
    };
    if !head.starts_with("HTTP/1.1 200") && !head.starts_with("HTTP/1.0 200") {
        return Health::Foreign {
            detail: lang.health_not_200(head.lines().next().unwrap_or("unknown")),
        };
    }
    if !body.contains(&format!("\"name\":\"{SERVICE_NAME}\"")) {
        return Health::Foreign {
            detail: lang.health_foreign().to_string(),
        };
    }
    Health::Ready {
        files: parse_asset_files(body),
    }
}

/// 从健康 JSON 中读取 `assets.files`。只做最小解析，避免为一次探测引入 JSON 依赖。
fn parse_asset_files(body: &str) -> usize {
    let Some(rest) = body.split("\"files\":").nth(1) else {
        return 0;
    };
    let digits: String = rest
        .trim_start()
        .chars()
        .take_while(|ch| ch.is_ascii_digit())
        .collect();
    digits.parse().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_tree(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "fleetfile-shell-{tag}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp");
        dir
    }

    fn touch(path: &Path) {
        std::fs::create_dir_all(path.parent().expect("parent")).expect("parent");
        std::fs::write(path, b"").expect("write");
    }

    #[test]
    fn exe_dir_wins() {
        let root = temp_tree("exe");
        let exe_dir = root.join("bin");
        let exe = exe_dir.join("FleetFileApp");
        touch(&exe);
        touch(&exe_dir.join("fleetfile"));
        let found = locate_in(Some(&exe), None, false, &[], Lang::En).expect("found");
        assert_eq!(
            found,
            std::fs::canonicalize(exe_dir.join("fleetfile")).unwrap()
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn resource_dir_is_checked_in_release() {
        let root = temp_tree("resource");
        let exe = root.join("usr/bin/FleetFileApp");
        touch(&exe);
        let resource = root.join("usr/lib/FleetFile");
        touch(&resource.join("fleetfile"));
        let found = locate_in(Some(&exe), Some(&resource), false, &[], Lang::ZhCn).expect("found");
        assert_eq!(
            found,
            std::fs::canonicalize(resource.join("fleetfile")).unwrap()
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn release_ignores_path() {
        let root = temp_tree("path");
        let exe = root.join("bin/FleetFileApp");
        touch(&exe);
        let path_dir = root.join("path");
        touch(&path_dir.join("fleetfile"));
        let error =
            locate_in(Some(&exe), None, false, &[path_dir], Lang::En).expect_err("must fail");
        assert!(
            error.contains("未找到 fleetfile") || error.contains("not found"),
            "{error}"
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn debug_falls_back_to_repo_target() {
        let root = temp_tree("dev");
        let exe = root.join("app/target/debug/FleetFileApp");
        touch(&exe);
        let repo_bin = root.join("target/debug/fleetfile");
        touch(&repo_bin);
        let found = locate_in(Some(&exe), None, true, &[], Lang::En).expect("found");
        assert_eq!(found, std::fs::canonicalize(repo_bin).unwrap());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn web_dir_prefers_resource_in_release() {
        let root = temp_tree("web");
        let exe_dir = root.join("usr/bin");
        let resource = root.join("usr/lib/FleetFile");
        touch(&resource.join("web/index.html"));
        let found =
            locate_web_in(Some(&exe_dir), Some(&resource), false, None, Lang::En).expect("found");
        assert_eq!(found, resource.join("web"));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn web_dir_reports_what_it_tried() {
        let root = temp_tree("web-missing");
        let error = locate_web_in(Some(&root), Some(&root), false, None, Lang::ZhCn)
            .expect_err("must fail");
        assert!(error.contains("未找到内置 Web UI"), "{error}");
        assert!(error.contains("index.html"), "{error}");
        let _ = std::fs::remove_dir_all(root);
    }

    fn serve_once(response: &'static str) -> (String, std::thread::JoinHandle<String>) {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr");
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            let mut request = [0u8; 2048];
            let read = stream.read(&mut request).unwrap_or(0);
            let _ = stream.write_all(response.as_bytes());
            String::from_utf8_lossy(&request[..read]).to_string()
        });
        (addr.to_string(), handle)
    }

    #[test]
    fn health_check_recognizes_fleetfile() {
        let (addr, handle) = serve_once(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n{\"ok\":true,\"name\":\"fleetfile\",\"assets\":{\"source\":\"disk\",\"files\":7}}",
        );
        let health = check_health(&addr, Lang::En);
        assert_eq!(health, Health::Ready { files: 7 });
        let request = handle.join().expect("join");
        assert!(request.contains("GET /api/health HTTP/1.1"), "{request}");
    }

    #[test]
    fn health_check_rejects_foreign_server() {
        let (addr, handle) = serve_once(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nConnection: close\r\n\r\n<html>other app</html>",
        );
        let health = check_health(&addr, Lang::En);
        assert!(matches!(health, Health::Foreign { .. }), "{health:?}");
        let _ = handle.join();
    }

    #[test]
    fn health_check_treats_incomplete_response_as_retryable() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr");
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            let mut request = [0u8; 1024];
            let _ = std::io::Read::read(&mut stream, &mut request);
            // Close without a response (connection reset / empty body).
        });
        let health = check_health(&addr.to_string(), Lang::En);
        assert_eq!(health, Health::Unreachable);
        let _ = handle.join();
    }

    #[test]
    fn health_parser_reads_files() {
        assert_eq!(
            parse_asset_files(
                r#"{"ok":true,"name":"fleetfile","assets":{"source":"disk","files":234}}"#
            ),
            234
        );
        assert_eq!(parse_asset_files(r#"{"ok":true}"#), 0);
    }
}
