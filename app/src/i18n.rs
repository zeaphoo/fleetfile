//! 桌面壳自己的文案：splash、启动/失败状态、关窗确认框。
//!
//! 语言默认跟随系统 locale（`sys-locale`，与 WebView 的 `navigator.language`
//! 同源），覆盖 `en` / `zh-CN`（与 Web UI 的 `fleetfile:lang` 两种语言对齐）。
//! 用户在界面里改过语言时，关窗确认框改用页面上报的 `fleetfile:lang`
//! （见 `quit`）；splash 出现在主窗口之前，只能按系统语言。
//!
//! `desktop.log` / `fleetfile.log` 的诊断日志保持中文，便于对照仓库文档。

/// 壳支持的语言，与 `web/src/i18n.js` 的两种 locale 对齐。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    ZhCn,
}

impl Lang {
    /// 系统语言；无法识别时按英文（与 UI 的默认一致）。
    pub fn detect() -> Self {
        Self::parse(sys_locale::get_locale().as_deref())
    }

    /// 任何 `zh*` → 简中（Web UI 只提供 zh/en），其他 → 英文。
    pub fn parse(raw: Option<&str>) -> Self {
        let raw = raw.unwrap_or_default().to_ascii_lowercase();
        if raw.starts_with("zh") {
            Self::ZhCn
        } else {
            Self::En
        }
    }

    fn pick(self, en: &'static str, zh_cn: &'static str) -> &'static str {
        match self {
            Self::En => en,
            Self::ZhCn => zh_cn,
        }
    }

    // ------------------------------------------------------------ splash 状态

    pub fn starting(self) -> &'static str {
        self.pick("Starting FleetFile…", "正在启动 FleetFile…")
    }

    pub fn running(self) -> &'static str {
        self.pick("Running", "运行中")
    }

    pub fn running_dev(self) -> &'static str {
        self.pick("Running · dev server", "运行中 · 开发服务器")
    }

    pub fn running_at(self, addr: &str) -> String {
        format!("{} · {addr}", self.running())
    }

    pub fn port_conflict_status(self) -> &'static str {
        self.pick("Port conflict", "端口冲突")
    }

    pub fn restarting_in(self, seconds: u64) -> String {
        match self {
            Self::En => format!("Crashed; restarting in {seconds}s"),
            Self::ZhCn => format!("异常退出，{seconds} 秒后重启"),
        }
    }

    pub fn fatal_title(self) -> &'static str {
        self.pick("Startup failed", "启动失败")
    }

    // ------------------------------------------------------------ splash 按钮

    pub fn retry(self) -> &'static str {
        self.pick("Retry", "重试")
    }

    pub fn open_log(self) -> &'static str {
        self.pick("Open log", "打开日志")
    }

    pub fn log_label(self) -> &'static str {
        self.pick("Log: ", "日志：")
    }

    // ------------------------------------------------------------ 失败分类

    pub fn failure_title(self, kind: crate::supervisor::FailureKind) -> &'static str {
        use crate::supervisor::FailureKind as K;
        match kind {
            K::MissingBinary => self.pick("Installation looks incomplete", "安装可能不完整"),
            K::NotExecutable => self.pick("fleetfile cannot run", "fleetfile 无法运行"),
            K::SpawnFailed => self.pick("The service failed to start", "服务启动失败"),
            K::PortConflict => self.pick("Port already in use", "端口被占用"),
            K::PortForbidden => self.pick("No permission for that port", "没有权限使用该端口"),
            K::ForeignServer => self.pick("Port taken by another program", "端口已被其他程序占用"),
            K::UiMissing => self.pick("Frontend assets missing", "前端资源缺失"),
            K::Crash => self.pick("FleetFile stopped", "FleetFile 已停止"),
            K::Timeout => self.pick(
                "The service did not become ready in time",
                "服务没有按时就绪",
            ),
            K::LoadTimeout => self.pick("Page load timed out", "页面加载超时"),
        }
    }

    pub fn failure_hint(self, kind: crate::supervisor::FailureKind) -> &'static str {
        use crate::supervisor::FailureKind as K;
        match kind {
            K::MissingBinary => self.pick(
                "The bundled fleetfile was not found. Common causes: an incomplete installer, files skipped while unzipping, or antivirus quarantine. Reinstall, or check the paths tried below.",
                "找不到随包分发的 fleetfile。常见原因：安装包不完整、解压时漏了文件、被杀毒软件隔离。请重新安装，或检查下方已尝试的路径。",
            ),
            K::NotExecutable => self.pick(
                "The bundled fleetfile is missing its execute permission, usually because of how the archive was extracted. Reinstall.",
                "内置的 fleetfile 缺少执行权限，通常是解压方式导致。请重新安装。",
            ),
            K::SpawnFailed => self.pick(
                "The system refused to start fleetfile; see the details below.",
                "系统拒绝启动 fleetfile，详情见下方。",
            ),
            K::PortConflict => self.pick(
                "The listening port is taken by another process. Close it and retry; if it is another FleetFile, quit that first, or change `port` in desktop.toml.",
                "监听端口已被其他进程占用。请关闭占用该端口的程序后重试；若占用者是另一个 FleetFile，请先退出它，或在 desktop.toml 中修改 port。",
            ),
            K::PortForbidden => self.pick(
                "Ports below 1024 require privileges. Use a port above 1024 in desktop.toml.",
                "1024 以下的端口需要特权。请在 desktop.toml 中改用 1024 以上的端口。",
            ),
            K::ForeignServer => self.pick(
                "The health check did not confirm fleetfile. The shell will not load a foreign page; free the port or change `port` in desktop.toml.",
                "健康检查没有确认到 fleetfile。桌面壳不会加载陌生页面；请释放该端口或修改 desktop.toml 中的 port。",
            ),
            K::UiMissing => self.pick(
                "fleetfile started but the bundled UI is empty. Rebuild the package: run `pnpm build:web`, then package again.",
                "fleetfile 已启动，但内置 UI 为空。请重新构建安装包：先执行 `pnpm build:web`，再重新打包。",
            ),
            K::Crash => self.pick(
                "The fleetfile process exited unexpectedly; the end of the log is below.",
                "fleetfile 进程异常退出，日志末尾见下方。",
            ),
            K::Timeout => self.pick(
                "20 seconds passed without a listening socket and health check; the end of the log is below.",
                "等待 20 秒仍未完成监听和健康检查，日志末尾见下方。",
            ),
            K::LoadTimeout => self.pick(
                "fleetfile was ready, but the main window did not finish loading in time. Retry, or check the log.",
                "fleetfile 已就绪，但主窗口没有在启动期限内加载完成。请重试，或查看日志。",
            ),
        }
    }

    pub fn log_end(self) -> &'static str {
        self.pick("—— end of log ——", "—— 日志末尾 ——")
    }

    // ------------------------------------------------------------ 退出确认

    pub fn quit_title(self) -> &'static str {
        self.pick("Quit FleetFile", "退出 FleetFile")
    }

    /// `tasks` 是终端会话数与正在进行的文件操作数之和。
    pub fn quit_message(self, tasks: usize) -> String {
        match (self, tasks) {
            (Self::En, 1) => "1 task is still running (a terminal session or a file operation). Quitting will interrupt it.".to_string(),
            (Self::En, n) => format!(
                "{n} tasks are still running (terminal sessions or file operations). Quitting will interrupt them."
            ),
            (Self::ZhCn, 1) => "还有 1 个任务在运行（终端会话或文件操作），退出会中断它。".to_string(),
            (Self::ZhCn, n) => format!("还有 {n} 个任务在运行（终端会话或文件操作），退出会中断它们。"),
        }
    }

    pub fn quit(self) -> &'static str {
        self.pick("Quit", "退出")
    }

    pub fn cancel(self) -> &'static str {
        self.pick("Cancel", "取消")
    }

    // ------------------------------------------------------------ 诊断详情

    pub fn bind_failed(self, addr: &str, kind: &str) -> String {
        match self {
            Self::En => format!(
                "Cannot listen on {addr} ({kind}). Free the port, or change `port` in desktop.toml and retry."
            ),
            Self::ZhCn => format!(
                "无法监听 {addr}（{kind}）。请释放该端口，或修改 desktop.toml 中的 port 后重试。"
            ),
        }
    }

    pub fn ui_empty(self, addr: &str, log_path: &str) -> String {
        let label = self.log_label();
        match self {
            Self::En => format!(
                "fleetfile is listening on {addr} but the bundled UI has 0 files.\n{label}{log_path}"
            ),
            Self::ZhCn => {
                format!("fleetfile 已在 {addr} 监听，但内置 UI 文件数为 0。\n{label}{log_path}")
            }
        }
    }

    pub fn exited_with(self, status: &str) -> String {
        match self {
            Self::En => format!("fleetfile exited: {status}"),
            Self::ZhCn => format!("fleetfile 已退出：{status}"),
        }
    }

    pub fn exited(self) -> &'static str {
        self.pick("fleetfile exited", "fleetfile 已退出")
    }

    pub fn waiting_health(self) -> &'static str {
        self.pick("Timed out waiting for the health check", "等待健康检查超时")
    }

    pub fn waiting_listening(self) -> &'static str {
        self.pick(
            "Did not receive the listening event",
            "未收到 listening 事件",
        )
    }

    pub fn timeout_detail(self, prefix: &str, seconds: u64, log_path: &str) -> String {
        let label = self.log_label();
        match self {
            Self::En => format!("{prefix} ({seconds}s).\n{label}{log_path}"),
            Self::ZhCn => format!("{prefix}（{seconds} 秒）。\n{label}{log_path}"),
        }
    }

    pub fn open_log_failed(self, path: &str, error: &str) -> String {
        match self {
            Self::En => format!("Cannot open the log {path}: {error}"),
            Self::ZhCn => format!("打开日志 {path} 失败：{error}"),
        }
    }

    pub fn spawn_failed(self, bin: &str, error: &str) -> String {
        match self {
            Self::En => format!("Cannot start {bin}: {error}"),
            Self::ZhCn => format!("启动 {bin} 失败：{error}"),
        }
    }

    pub fn no_stdin(self) -> &'static str {
        self.pick(
            "Cannot get fleetfile's stdin pipe",
            "无法取得 fleetfile 的 stdin 管道",
        )
    }

    pub fn data_dir_failed(self, error: &str) -> String {
        match self {
            Self::En => format!("Cannot resolve the app data directory: {error}"),
            Self::ZhCn => format!("无法解析应用数据目录：{error}"),
        }
    }

    pub fn create_data_dir_failed(self, path: &str, error: &str) -> String {
        match self {
            Self::En => format!("Cannot create the data directory {path}: {error}"),
            Self::ZhCn => format!("创建数据目录 {path} 失败：{error}"),
        }
    }

    pub fn binary_not_found(self, tried: &str) -> String {
        match self {
            Self::En => format!("fleetfile executable not found. Tried:\n  - {tried}"),
            Self::ZhCn => format!("未找到 fleetfile 可执行文件。已尝试：\n  - {tried}"),
        }
    }

    pub fn path_entry(self) -> &'static str {
        self.pick("fleetfile in PATH directories", "PATH 各目录下的 fleetfile")
    }

    pub fn web_dir_missing(self, tried: &str) -> String {
        match self {
            Self::En => format!(
                "The bundled web UI (index.html) was not found. Tried:\n  - {tried}\nBuild it first with `pnpm build:web`, then package again."
            ),
            Self::ZhCn => format!(
                "未找到内置 Web UI（index.html）。已尝试：\n  - {tried}\n请先执行 `pnpm build:web` 再打包。"
            ),
        }
    }

    pub fn invalid_listen_addr(self, addr: &str) -> String {
        match self {
            Self::En => format!("Invalid listen address: {addr}"),
            Self::ZhCn => format!("监听地址非法：{addr}"),
        }
    }

    pub fn health_not_200(self, line: &str) -> String {
        match self {
            Self::En => format!("Health endpoint returned a non-200 response: {line}"),
            Self::ZhCn => format!("健康接口返回非 200：{line}"),
        }
    }

    pub fn health_foreign(self) -> &'static str {
        self.pick(
            "The port is held by another program (health response is not fleetfile)",
            "端口由其他程序占用（健康响应不是 fleetfile）",
        )
    }

    pub fn invalid_console_url(self, target: &str) -> String {
        match self {
            Self::En => format!("Invalid console URL: {target}"),
            Self::ZhCn => format!("控制台地址非法：{target}"),
        }
    }

    pub fn main_window_failed(self, error: &str) -> String {
        match self {
            Self::En => format!("Cannot create the main window: {error}"),
            Self::ZhCn => format!("创建主窗口失败：{error}"),
        }
    }

    pub fn main_window_timeout(self, seconds: u64, log_path: &str) -> String {
        let label = self.log_label();
        match self {
            Self::En => format!(
                "The main window did not finish loading within {seconds} seconds.\n{label}{log_path}"
            ),
            Self::ZhCn => {
                format!("主窗口在启动期限（{seconds} 秒）内没有加载完成。\n{label}{log_path}")
            }
        }
    }

    pub fn supervisor_missing(self) -> &'static str {
        self.pick("The supervisor is not ready yet", "监督器尚未初始化")
    }

    pub fn unknown_action(self, action: &str) -> String {
        match self {
            Self::En => format!("Unknown desktop action: {action}"),
            Self::ZhCn => format!("未知桌面动作：{action}"),
        }
    }

    pub fn create_log_failed(self, error: &str) -> String {
        match self {
            Self::En => format!("Cannot create the log: {error}"),
            Self::ZhCn => format!("创建日志失败：{error}"),
        }
    }

    pub fn open_path_failed(self, path: &str, error: &str) -> String {
        match self {
            Self::En => format!("Cannot open {path}: {error}"),
            Self::ZhCn => format!("打开 {path} 失败：{error}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_tags_map_to_the_supported_locales() {
        assert_eq!(Lang::parse(Some("zh-CN")), Lang::ZhCn);
        assert_eq!(Lang::parse(Some("zh")), Lang::ZhCn);
        assert_eq!(Lang::parse(Some("zh-Hans-CN")), Lang::ZhCn);
        assert_eq!(Lang::parse(Some("zh-TW")), Lang::ZhCn);
        assert_eq!(Lang::parse(Some("en-US")), Lang::En);
        assert_eq!(Lang::parse(Some("de")), Lang::En);
        assert_eq!(Lang::parse(None), Lang::En);
        assert_eq!(Lang::parse(Some("")), Lang::En);
    }

    #[test]
    fn every_language_has_complete_quit_copy() {
        for lang in [Lang::En, Lang::ZhCn] {
            assert!(!lang.starting().is_empty());
            assert!(!lang.fatal_title().is_empty());
            assert!(!lang.quit_title().is_empty());
            assert!(!lang.quit().is_empty());
            assert!(!lang.cancel().is_empty());
            assert!(lang.quit_message(2).contains('2'));
        }
        assert_eq!(
            Lang::En.quit_message(1),
            "1 task is still running (a terminal session or a file operation). Quitting will interrupt it."
        );
        assert_eq!(
            Lang::En.quit_message(3),
            "3 tasks are still running (terminal sessions or file operations). Quitting will interrupt them."
        );
        assert_eq!(
            Lang::ZhCn.quit_message(1),
            "还有 1 个任务在运行（终端会话或文件操作），退出会中断它。"
        );
        assert_eq!(
            Lang::ZhCn.quit_message(3),
            "还有 3 个任务在运行（终端会话或文件操作），退出会中断它们。"
        );
    }

    #[test]
    fn details_keep_their_placeholders() {
        assert!(Lang::En
            .bind_failed("127.0.0.1:1", "in-use")
            .contains("127.0.0.1:1"));
        assert!(Lang::ZhCn
            .timeout_detail("等待健康检查超时", 20, "/tmp/log")
            .contains("/tmp/log"));
        assert!(Lang::ZhCn.binary_not_found("a\n  - b").contains("a\n  - b"));
        assert!(Lang::En.main_window_timeout(20, "/tmp/log").contains("20"));
    }
}
