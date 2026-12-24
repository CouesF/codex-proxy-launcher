use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use arboard::Clipboard;
use tauri::{Manager, State};

use crate::agy;
use crate::codex_cli;
use crate::collaboration;
use crate::detector;
use crate::forwarder::{self, ForwarderHub};
use crate::launcher::{self, LauncherState};
use crate::logger::AppLogger;
use crate::proxy;
use crate::store::SettingsStore;
use crate::types::{
    ActionResult, AgyInfo, AgyInstallProgress, AgyLoginStart, CodexAppInfo, CodexCliInfo,
    CodexProxyConfig, CodexStatus, CollaborationFlags, CollaborationStatus, GuiClient,
    LaunchResult, ProxyTestResult, ProxyTestStage, TrafficVerificationResult, WorkspaceSnapshot,
};

#[derive(Clone)]
pub struct AppState {
    store: SettingsStore,
    logger: AppLogger,
    home: PathBuf,
    codex_launcher: Arc<Mutex<LauncherState>>,
    antigravity_launcher: Arc<Mutex<LauncherState>>,
    devin_launcher: Arc<Mutex<LauncherState>>,
    forwarders: Arc<ForwarderHub>,
    agy_login: Arc<Mutex<Option<agy::LoginSession>>>,
}

fn detect_codex_app(state: &AppState) -> CodexAppInfo {
    detector::detect(
        state.store.selected_app_path().as_deref(),
        &state.home,
        &state.logger,
    )
}

fn detect_antigravity_app(state: &AppState) -> CodexAppInfo {
    detector::detect_antigravity(
        state.store.selected_antigravity_path().as_deref(),
        &state.home,
        &state.logger,
    )
}

fn detect_agy_cli(state: &AppState) -> AgyInfo {
    agy::detect(
        state.store.selected_agy_path().as_deref(),
        &state.home,
        &state.logger,
    )
}

fn snapshot(state: &AppState) -> WorkspaceSnapshot {
    let config = state.store.get_config();
    let proxy_ready = config.enabled && crate::core::validate_config(&config).is_ok();
    let codex = detect_codex_app(state);
    let antigravity = detect_antigravity_app(state);
    let agy = detect_agy_cli(state);
    let codex_cli = detect_codex_cli(state, &codex);
    let collaboration = collaboration::status(
        &state.home,
        state.store.collaboration_flags(),
        &codex,
        &agy,
        proxy_ready,
    );
    WorkspaceSnapshot {
        codex,
        codex_cli,
        antigravity,
        devin: detect_gui(state, GuiClient::Devin),
        agy,
        collaboration,
    }
}

fn detect_codex_cli(state: &AppState, codex: &CodexAppInfo) -> CodexCliInfo {
    codex_cli::inspect(codex, &state.home, &state.logger)
}

fn launcher_for(state: &AppState, client: GuiClient) -> &Arc<Mutex<LauncherState>> {
    match client {
        GuiClient::Codex => &state.codex_launcher,
        GuiClient::Antigravity => &state.antigravity_launcher,
        GuiClient::Devin => &state.devin_launcher,
    }
}

fn detect_gui(state: &AppState, client: GuiClient) -> CodexAppInfo {
    match client {
        GuiClient::Codex => detect_codex_app(state),
        GuiClient::Antigravity => detect_antigravity_app(state),
        GuiClient::Devin => detector::detect_devin(
            state.store.selected_devin_path().as_deref(),
            &state.home,
            &state.logger,
        ),
    }
}

async fn blocking<T, F>(operation: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, String> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(operation)
        .await
        .map_err(|error| error.to_string())?
}

fn parse_client(client: &str) -> Result<GuiClient, String> {
    match client {
        "codex" => Ok(GuiClient::Codex),
        "antigravity" => Ok(GuiClient::Antigravity),
        "devin" => Ok(GuiClient::Devin),
        _ => Err("未知客户端。".into()),
    }
}

#[tauri::command]
pub async fn get_config(state: State<'_, AppState>) -> Result<CodexProxyConfig, String> {
    let state = state.inner().clone();
    blocking(move || Ok(state.store.get_config())).await
}

#[tauri::command]
pub async fn save_config(
    config: CodexProxyConfig,
    state: State<'_, AppState>,
) -> Result<CodexProxyConfig, String> {
    let state = state.inner().clone();
    blocking(move || state.store.save_config(config)).await
}

#[tauri::command]
pub async fn detect_workspace(state: State<'_, AppState>) -> Result<WorkspaceSnapshot, String> {
    let state = state.inner().clone();
    blocking(move || Ok(snapshot(&state))).await
}

#[tauri::command]
pub async fn detect_codex(state: State<'_, AppState>) -> Result<CodexAppInfo, String> {
    let state = state.inner().clone();
    blocking(move || Ok(detect_codex_app(&state))).await
}

#[tauri::command]
pub async fn choose_codex(state: State<'_, AppState>) -> Result<CodexAppInfo, String> {
    choose_gui(state, GuiClient::Codex).await
}

#[tauri::command]
pub async fn choose_antigravity(state: State<'_, AppState>) -> Result<CodexAppInfo, String> {
    choose_gui(state, GuiClient::Antigravity).await
}

#[tauri::command]
pub async fn choose_devin(state: State<'_, AppState>) -> Result<CodexAppInfo, String> {
    choose_gui(state, GuiClient::Devin).await
}

#[tauri::command]
pub async fn open_devin_download() -> Result<(), String> {
    blocking(move || {
        #[cfg(target_os = "macos")]
        let mut command = Command::new("/usr/bin/open");
        #[cfg(target_os = "windows")]
        let mut command = {
            let mut command = Command::new("rundll32.exe");
            command.arg("url.dll,FileProtocolHandler");
            command
        };
        let status = command
            .arg("https://devin.ai/download")
            .status()
            .map_err(|error| format!("无法打开 Devin 官方下载页：{error}"))?;
        status
            .success()
            .then_some(())
            .ok_or("无法打开 Devin 官方下载页。".into())
    })
    .await
}

async fn choose_gui(state: State<'_, AppState>, client: GuiClient) -> Result<CodexAppInfo, String> {
    let state = state.inner().clone();
    blocking(move || {
        let selected = gui_file_dialog(client).pick_file();
        let Some(path) = selected else {
            return Ok(detect_gui(&state, client));
        };
        let inspected = detector::inspect(&path, &state.logger);
        if inspected.executable_path.is_some() {
            state.store.save_selected_gui_path(&path, client)?;
        }
        Ok(inspected)
    })
    .await
}

#[tauri::command]
pub async fn test_proxy(
    config: CodexProxyConfig,
    state: State<'_, AppState>,
) -> Result<ProxyTestResult, String> {
    let state = state.inner().clone();
    blocking(move || {
        let saved = state.store.save_config(config)?;
        let effective = match forwarder::resolve(&state.forwarders, &saved, &state.logger) {
            Ok(value) => value,
            Err(message) => {
                return Ok(ProxyTestResult {
                    success: false,
                    latency: None,
                    message,
                    proxy_address: "无效配置".into(),
                    stage: ProxyTestStage::Validation,
                })
            }
        };
        refresh_collaboration(&state, &effective);
        Ok(proxy::test(&effective, &state.logger))
    })
    .await
}

#[tauri::command]
pub async fn copy_launch_script(
    config: CodexProxyConfig,
    client: String,
    state: State<'_, AppState>,
) -> Result<ActionResult, String> {
    let state = state.inner().clone();
    blocking(move || {
        let client = parse_client(&client)?;
        let config = state.store.save_config(config)?;
        let config = forwarder::resolve(&state.forwarders, &config, &state.logger)?;
        let info = detect_gui(&state, client);
        state.logger.ensure_directory()?;
        let script =
            launcher::build_launch_script(&info, &config, state.logger.directory(), client)?;
        Clipboard::new()
            .and_then(|mut clipboard| clipboard.set_text(script))
            .map_err(|error| format!("无法写入剪贴板：{error}"))?;
        Ok(ActionResult {
            success: true,
            message: format!("{} 启动脚本已复制，可直接粘贴到终端运行。", client.label()),
        })
    })
    .await
}

#[tauri::command]
pub async fn launch_client(
    config: CodexProxyConfig,
    client: String,
    state: State<'_, AppState>,
) -> Result<LaunchResult, String> {
    let state = state.inner().clone();
    blocking(move || {
        let client = parse_client(&client)?;
        let config = state.store.save_config(config)?;
        let config = forwarder::resolve(&state.forwarders, &config, &state.logger)?;
        if client != GuiClient::Devin {
            refresh_collaboration(&state, &config);
        }
        let info = detect_gui(&state, client);
        Ok(launcher::launch_with_proxy_for(
            &info,
            &config,
            &state.home,
            launcher_for(&state, client),
            &state.logger,
            client,
        ))
    })
    .await
}

#[tauri::command]
pub async fn launch_codex(
    config: CodexProxyConfig,
    state: State<'_, AppState>,
) -> Result<LaunchResult, String> {
    launch_client(config, "codex".into(), state).await
}

#[tauri::command]
pub async fn launch_client_directly(
    client: String,
    state: State<'_, AppState>,
) -> Result<LaunchResult, String> {
    let state = state.inner().clone();
    blocking(move || {
        let client = parse_client(&client)?;
        let info = detect_gui(&state, client);
        Ok(launcher::launch_directly_for(
            &info,
            launcher_for(&state, client),
            &state.logger,
            client,
        ))
    })
    .await
}

#[tauri::command]
pub async fn launch_codex_directly(state: State<'_, AppState>) -> Result<LaunchResult, String> {
    launch_client_directly("codex".into(), state).await
}

#[tauri::command]
pub async fn verify_proxy_traffic(
    config: CodexProxyConfig,
    client: String,
    state: State<'_, AppState>,
) -> Result<TrafficVerificationResult, String> {
    let state = state.inner().clone();
    blocking(move || {
        let client = parse_client(&client)?;
        let config = state.store.save_config(config)?;
        let config = forwarder::resolve(&state.forwarders, &config, &state.logger)?;
        Ok(launcher::verify_proxy_traffic_for(
            &config,
            launcher_for(&state, client),
            &state.logger,
            client,
        ))
    })
    .await
}

#[tauri::command]
pub async fn stop_client(
    client: String,
    state: State<'_, AppState>,
) -> Result<ActionResult, String> {
    let state = state.inner().clone();
    blocking(move || {
        let client = parse_client(&client)?;
        let info = detect_gui(&state, client);
        Ok(launcher::stop_for(&info, &state.logger, client))
    })
    .await
}

#[tauri::command]
pub async fn stop_codex(state: State<'_, AppState>) -> Result<ActionResult, String> {
    stop_client("codex".into(), state).await
}

#[tauri::command]
pub async fn get_client_status(
    client: String,
    state: State<'_, AppState>,
) -> Result<CodexStatus, String> {
    let state = state.inner().clone();
    blocking(move || {
        let client = parse_client(&client)?;
        let info = detect_gui(&state, client);
        Ok(launcher::status(&info, launcher_for(&state, client)))
    })
    .await
}

#[tauri::command]
pub async fn get_codex_status(state: State<'_, AppState>) -> Result<CodexStatus, String> {
    get_client_status("codex".into(), state).await
}

#[tauri::command]
pub async fn get_agy_install_progress(
    state: State<'_, AppState>,
) -> Result<AgyInstallProgress, String> {
    let state = state.inner().clone();
    blocking(move || Ok(agy::install_progress(&state.home))).await
}

#[tauri::command]
pub async fn install_agy(
    config: CodexProxyConfig,
    state: State<'_, AppState>,
) -> Result<ActionResult, String> {
    let state = state.inner().clone();
    blocking(move || {
        let config = state.store.save_config(config)?;
        let config = forwarder::resolve(&state.forwarders, &config, &state.logger)?;
        if !config.enabled {
            return Ok(ActionResult {
                success: false,
                message: "请先启用代理，再通过代理安装 agy。".into(),
            });
        }
        let proxy_test = proxy::test(&config, &state.logger);
        if !proxy_test.success {
            return Ok(ActionResult {
                success: false,
                message: format!("代理不可用，未开始安装 agy：{}", proxy_test.message),
            });
        }
        Ok(agy::install_with_proxy(&state.home, &config, &state.logger))
    })
    .await
}

#[tauri::command]
pub async fn login_agy(
    config: CodexProxyConfig,
    state: State<'_, AppState>,
) -> Result<AgyLoginStart, String> {
    let state = state.inner().clone();
    blocking(move || {
        let config = state.store.save_config(config)?;
        let config = forwarder::resolve(&state.forwarders, &config, &state.logger)?;
        let proxy_test = proxy::test(&config, &state.logger);
        if config.enabled && !proxy_test.success {
            return Ok(AgyLoginStart {
                success: false,
                message: format!("代理不可用，未启动 agy 登录：{}", proxy_test.message),
                url: None,
            });
        }
        let info = detect_agy_cli(&state);
        let mut session = state
            .agy_login
            .lock()
            .map_err(|_| "登录会话状态无效。".to_string())?;
        Ok(agy::start_login(
            &info,
            &config,
            &state.logger,
            &mut session,
        ))
    })
    .await
}

#[tauri::command]
pub async fn submit_agy_login_code(
    code: String,
    config: CodexProxyConfig,
    state: State<'_, AppState>,
) -> Result<ActionResult, String> {
    let state = state.inner().clone();
    blocking(move || {
        let config = forwarder::resolve(&state.forwarders, &config, &state.logger)?;
        let info = detect_agy_cli(&state);
        let mut session = state
            .agy_login
            .lock()
            .map_err(|_| "登录会话状态无效。".to_string())?;
        Ok(agy::submit_login_code(&code, &mut session, &info, &config))
    })
    .await
}

#[tauri::command]
pub async fn copy_agy_login_url(
    url: String,
    state: State<'_, AppState>,
) -> Result<ActionResult, String> {
    let _ = state;
    blocking(move || {
        Clipboard::new()
            .and_then(|mut clipboard| clipboard.set_text(url))
            .map_err(|error| format!("无法复制登录链接：{error}"))?;
        Ok(ActionResult {
            success: true,
            message: "登录链接已复制。".into(),
        })
    })
    .await
}

#[tauri::command]
pub async fn launch_agy(
    config: CodexProxyConfig,
    state: State<'_, AppState>,
) -> Result<ActionResult, String> {
    let state = state.inner().clone();
    blocking(move || {
        let config = state.store.save_config(config)?;
        Ok(launch_agy_with_config(&state, config))
    })
    .await
}

fn launch_agy_with_config(state: &AppState, config: CodexProxyConfig) -> ActionResult {
    let config = match forwarder::resolve(&state.forwarders, &config, &state.logger) {
        Ok(value) => value,
        Err(message) => {
            return ActionResult {
                success: false,
                message,
            }
        }
    };
    if !config.enabled {
        return ActionResult {
            success: false,
            message: "请先启用代理，再用启动器启动 agy。".into(),
        };
    }
    let proxy_test = proxy::test(&config, &state.logger);
    if !proxy_test.success {
        return ActionResult {
            success: false,
            message: format!("代理不可用，未启动 agy：{}", proxy_test.message),
        };
    }
    refresh_collaboration(state, &config);
    let info = detect_agy_cli(state);
    let info = agy::refresh_status(&info, Some(&config));
    agy::launch_terminal(&info, &config, &state.logger)
}

fn refresh_collaboration(state: &AppState, config: &CodexProxyConfig) {
    let flags = state.store.collaboration_flags();
    if !flags.enabled() {
        return;
    }
    let agy = detect_agy_cli(state);
    let codex = detect_codex_app(state);
    let _ = collaboration::refresh_proxy(&state.home, flags, &codex, &agy, config);
}

fn should_launch_agy_on_start() -> bool {
    std::env::args().any(|argument| argument == "--launch-agy")
        || std::env::var("CODEX_PROXY_LAUNCH_AGY").ok().as_deref() == Some("1")
}

#[tauri::command]
pub async fn refresh_agy(
    config: CodexProxyConfig,
    state: State<'_, AppState>,
) -> Result<AgyInfo, String> {
    let state = state.inner().clone();
    blocking(move || {
        let config = forwarder::resolve(&state.forwarders, &config, &state.logger).ok();
        let info = detect_agy_cli(&state);
        Ok(agy::refresh_status(&info, config.as_ref()))
    })
    .await
}

fn prepare_cli_proxy(
    state: &AppState,
    config: CodexProxyConfig,
) -> Result<CodexProxyConfig, ActionResult> {
    let config = state
        .store
        .save_config(config)
        .map_err(|message| ActionResult {
            success: false,
            message,
        })?;
    let config =
        forwarder::resolve(&state.forwarders, &config, &state.logger).map_err(|message| {
            ActionResult {
                success: false,
                message,
            }
        })?;
    if !config.enabled {
        return Err(ActionResult {
            success: false,
            message: "请先启用代理。".into(),
        });
    }
    let proxy_test = proxy::test(&config, &state.logger);
    if !proxy_test.success {
        return Err(ActionResult {
            success: false,
            message: format!("代理不可用：{}", proxy_test.message),
        });
    }
    Ok(config)
}

#[tauri::command]
pub async fn install_codex_cli(
    config: CodexProxyConfig,
    state: State<'_, AppState>,
) -> Result<ActionResult, String> {
    let state = state.inner().clone();
    blocking(move || {
        let config = match prepare_cli_proxy(&state, config) {
            Ok(value) => value,
            Err(result) => return Ok(result),
        };
        let codex = detect_codex_app(&state);
        Ok(codex_cli::install_with_proxy(
            &codex,
            &state.home,
            &config,
            &state.logger,
        ))
    })
    .await
}

#[tauri::command]
pub async fn launch_codex_cli(
    config: CodexProxyConfig,
    state: State<'_, AppState>,
) -> Result<ActionResult, String> {
    let state = state.inner().clone();
    blocking(move || {
        let config = match prepare_cli_proxy(&state, config) {
            Ok(value) => value,
            Err(result) => return Ok(result),
        };
        let info = snapshot(&state).codex_cli;
        Ok(codex_cli::launch_terminal(&info, &config, &state.logger))
    })
    .await
}

#[tauri::command]
pub async fn login_codex_cli(
    config: CodexProxyConfig,
    state: State<'_, AppState>,
) -> Result<ActionResult, String> {
    let state = state.inner().clone();
    blocking(move || {
        let config = match prepare_cli_proxy(&state, config) {
            Ok(value) => value,
            Err(result) => return Ok(result),
        };
        let info = snapshot(&state).codex_cli;
        Ok(codex_cli::launch_login(&info, &config, &state.logger))
    })
    .await
}

#[tauri::command]
pub async fn refresh_codex_cli(state: State<'_, AppState>) -> Result<CodexCliInfo, String> {
    let state = state.inner().clone();
    blocking(move || Ok(snapshot(&state).codex_cli)).await
}

#[tauri::command]
pub async fn set_collaboration(
    codex_to_agy: bool,
    agy_to_codex: bool,
    config: CodexProxyConfig,
    state: State<'_, AppState>,
) -> Result<CollaborationStatus, String> {
    let state = state.inner().clone();
    blocking(move || {
        let flags = CollaborationFlags {
            codex_to_agy,
            agy_to_codex,
        };
        let saved = state.store.save_config(config)?;
        let effective = forwarder::resolve(&state.forwarders, &saved, &state.logger)?;
        let agy = detect_agy_cli(&state);
        let codex = detect_codex_app(&state);
        collaboration::apply(&state.home, flags, &codex, &agy, &effective)?;
        state.store.set_collaboration_flags(flags)?;
        Ok(snapshot(&state).collaboration)
    })
    .await
}

#[tauri::command]
pub async fn open_logs(state: State<'_, AppState>) -> Result<ActionResult, String> {
    let state = state.inner().clone();
    blocking(move || {
        state.logger.ensure_directory()?;
        let status = open_directory_command(state.logger.directory())
            .status()
            .map_err(|error| error.to_string())?;
        Ok(ActionResult {
            success: status.success(),
            message: if status.success() {
                "已打开日志目录。".into()
            } else {
                format!("无法打开日志目录：{status}")
            },
        })
    })
    .await
}

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let app_data = app.path().app_data_dir()?;
            let home = app.path().home_dir()?;
            #[cfg(target_os = "windows")]
            if let Err(error) = crate::windows_dotenv::recover_interrupted_launch(&home) {
                eprintln!("无法恢复上次 Codex 临时代理配置：{error}");
            }
            let log_directory = platform_log_directory(app, &home)?;
            app.manage(AppState {
                store: SettingsStore::new(&app_data),
                logger: AppLogger::new(&log_directory),
                home,
                codex_launcher: Arc::new(Mutex::new(LauncherState::default())),
                antigravity_launcher: Arc::new(Mutex::new(LauncherState::default())),
                devin_launcher: Arc::new(Mutex::new(LauncherState::default())),
                forwarders: Arc::new(ForwarderHub::new()),
                agy_login: Arc::new(Mutex::new(None)),
            });
            if should_launch_agy_on_start() {
                let handle = app.handle().clone();
                thread::spawn(move || {
                    thread::sleep(Duration::from_millis(600));
                    let state = handle.state::<AppState>().inner().clone();
                    let result = launch_agy_with_config(&state, state.store.get_config());
                    state.logger.log(
                        if result.success { "INFO" } else { "ERROR" },
                        &result.message,
                        None,
                    );
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_config,
            save_config,
            detect_workspace,
            detect_codex,
            choose_codex,
            choose_antigravity,
            choose_devin,
            open_devin_download,
            test_proxy,
            copy_launch_script,
            launch_client,
            launch_codex,
            launch_client_directly,
            launch_codex_directly,
            verify_proxy_traffic,
            stop_client,
            stop_codex,
            get_client_status,
            get_codex_status,
            get_agy_install_progress,
            install_agy,
            login_agy,
            submit_agy_login_code,
            copy_agy_login_url,
            launch_agy,
            refresh_agy,
            install_codex_cli,
            launch_codex_cli,
            login_codex_cli,
            refresh_codex_cli,
            set_collaboration,
            open_logs
        ])
        .run(tauri::generate_context!())
        .expect("运行代理启动器失败");
}

#[cfg(target_os = "macos")]
fn gui_file_dialog(client: GuiClient) -> rfd::FileDialog {
    rfd::FileDialog::new()
        .set_title(match client {
            GuiClient::Codex => "选择 Codex.app",
            GuiClient::Antigravity => "选择 Antigravity.app",
            GuiClient::Devin => "选择 Devin Desktop.app / Windsurf.app",
        })
        .set_directory("/Applications")
        .add_filter("macOS 应用", &["app"])
}

#[cfg(target_os = "windows")]
fn gui_file_dialog(client: GuiClient) -> rfd::FileDialog {
    rfd::FileDialog::new()
        .set_title(match client {
            GuiClient::Codex => "选择 Codex.exe 或 ChatGPT.exe",
            GuiClient::Antigravity => "选择 Antigravity.exe",
            GuiClient::Devin => "选择 Devin Desktop / Windsurf 可执行文件",
        })
        .add_filter("Windows 应用", &["exe"])
}

#[cfg(target_os = "macos")]
fn open_directory_command(path: &std::path::Path) -> Command {
    let mut command = Command::new("/usr/bin/open");
    command.arg(path);
    command
}

#[cfg(target_os = "windows")]
fn open_directory_command(path: &std::path::Path) -> Command {
    let mut command = Command::new("explorer.exe");
    command.arg(path);
    command
}

#[cfg(target_os = "macos")]
fn platform_log_directory(_app: &tauri::App, home: &std::path::Path) -> tauri::Result<PathBuf> {
    Ok(home.join("Library/Logs/CodexProxy"))
}

#[cfg(target_os = "windows")]
fn platform_log_directory(app: &tauri::App, _home: &std::path::Path) -> tauri::Result<PathBuf> {
    app.path().app_log_dir()
}
