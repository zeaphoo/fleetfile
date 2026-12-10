//! 关窗即退出：还有任务在跑时先确认。
//!
//! 主窗口没有任何 Tauri 能力（见 `capabilities/default.json`），所以确认框由
//! 壳自己弹系统原生对话框，而不是让页面用 `beforeunload` 兜底。子进程清理复用
//! [`Supervisor::shutdown`]：SIGTERM 整个进程组，5 秒后 SIGKILL。
//!
//! FleetFile 的“任务”是终端会话（PTY）与正在进行的文件操作（复制/移动/压缩/
//! 解压/摘要/比较/查重）。确认框语言跟随界面语言：页面每秒心跳上报
//! `fleetfile:lang`，`/api/desktop/running` 原样带回（见 `i18n`）。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use tauri::{AppHandle, ExitRequestApi, Manager};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

use crate::http;
use crate::i18n::Lang;
use crate::supervisor::Supervisor;
use crate::window::MAIN;

/// 一次只问一次：重复点关闭/多次 Cmd+Q 不会叠出多个对话框。
static CONFIRMING: AtomicBool = AtomicBool::new(false);

/// `GET /api/desktop/running` 的内容。服务不可达时按“没有任务在跑”处理：
/// 子进程已经死了，没有什么可保护的。
struct RunningState {
    tasks: usize,
    lang: Lang,
}

fn running_state(port: u16) -> RunningState {
    let Some(body) = http::get_body(port, "/api/desktop/running") else {
        return RunningState {
            tasks: 0,
            lang: Lang::En,
        };
    };
    parse_running(&body)
}

fn parse_running(body: &str) -> RunningState {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(body) else {
        return RunningState {
            tasks: 0,
            lang: Lang::En,
        };
    };
    let sessions = value
        .get("sessions")
        .and_then(serde_json::Value::as_array)
        .map(|items| items.iter().filter(|item| item.is_string()).count())
        .unwrap_or(0);
    let operations = value
        .get("operations")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0) as usize;
    let lang = Lang::parse(value.get("lang").and_then(serde_json::Value::as_str));
    RunningState {
        tasks: sessions + operations,
        lang,
    }
}

/// 用户要求退出（关窗、Cmd+Q）：有任务在跑就先确认，否则直接清理退出。
///
/// 对话框自己会投递回主线程并异步回调；结论回到这里时再起一个线程做清理，
/// 避免阻塞事件循环。
pub fn request_quit(app: &AppHandle, supervisor: &Arc<Supervisor>) {
    if CONFIRMING.swap(true, Ordering::SeqCst) {
        return;
    }
    let handle = app.clone();
    let supervisor = Arc::clone(supervisor);
    std::thread::spawn(move || {
        let running = running_state(supervisor.port());
        if running.tasks == 0 {
            CONFIRMING.store(false, Ordering::SeqCst);
            finish(&handle, &supervisor);
            return;
        }
        let lang = running.lang;
        let quit_handle = handle.clone();
        let quit_supervisor = Arc::clone(&supervisor);
        handle
            .dialog()
            .message(lang.quit_message(running.tasks))
            .title(lang.quit_title())
            .kind(MessageDialogKind::Warning)
            .buttons(MessageDialogButtons::OkCancelCustom(
                lang.quit().to_string(),
                lang.cancel().to_string(),
            ))
            .show(move |confirmed| {
                CONFIRMING.store(false, Ordering::SeqCst);
                if confirmed {
                    finish(&quit_handle, &quit_supervisor);
                }
            });
    });
}

/// 清理子进程树后退出。清理最多要几秒（等 SIGTERM 的宽限期）。
fn finish(app: &AppHandle, supervisor: &Arc<Supervisor>) {
    let handle = app.clone();
    let supervisor = Arc::clone(supervisor);
    std::thread::spawn(move || {
        supervisor.shutdown();
        handle.exit(0);
    });
}

/// 平台发起的退出（macOS Cmd+Q、注销/关机）：没有窗口可拦，只能拦事件。
///
/// - 控制台在运行且主窗口在：先确认，再决定放行还是留在原地。
/// - 控制台在运行但没有主窗口：看门狗正在重建窗口，静默拦下，重建完继续跑。
/// - 其余（启动中、失败页）：放行，`RunEvent::Exit` 仍会清理子进程。
pub fn on_exit_requested(app: &AppHandle, api: &ExitRequestApi) {
    let Some(supervisor) = app.try_state::<Arc<Supervisor>>() else {
        return;
    };
    if !supervisor.running() {
        return;
    }
    api.prevent_exit();
    if app.get_webview_window(MAIN).is_some() {
        request_quit(app, &supervisor);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_sessions_and_operations() {
        let running = parse_running(r#"{"sessions":["a","b"],"operations":2,"lang":"zh"}"#);
        assert_eq!(running.tasks, 4);
        assert_eq!(running.lang, Lang::ZhCn);
        let running = parse_running(r#"{"sessions":[],"operations":0}"#);
        assert_eq!(running.tasks, 0);
        assert_eq!(running.lang, Lang::En);
    }

    #[test]
    fn parses_running_leniently() {
        assert_eq!(parse_running(r#"{"sessions":null}"#).tasks, 0);
        assert_eq!(parse_running(r#"{"sessions":[1,null]}"#).tasks, 0);
        assert_eq!(parse_running(r#"{"operations":-1}"#).tasks, 0);
        assert_eq!(parse_running("not json").tasks, 0);
        assert_eq!(parse_running("").tasks, 0);
    }

    #[test]
    fn an_unknown_language_falls_back_to_english() {
        let running = parse_running(r#"{"sessions":["a"],"lang":"de-DE"}"#);
        assert_eq!(running.lang, Lang::En);
        let running = parse_running(r#"{"sessions":["a"]}"#);
        assert_eq!(running.lang, Lang::En);
    }
}
