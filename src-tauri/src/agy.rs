use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

#[cfg(target_os = "macos")]
use crate::core::shell_quote;
use crate::core::{cli_proxy_environment, with_singapore_timezone};
use crate::logger::AppLogger;
use crate::types::{ActionResult, AgyInfo, AgyInstallProgress, AgyLoginStart, CodexProxyConfig};

pub struct LoginSession {
    child: Child,
    stdin: ChildStdin,
    url: String,
}

pub fn detect(preferred_path: Option<&str>, home: &Path, logger: &AppLogger) -> AgyInfo {
    if let Some(path) = preferred_path.and_then(existing_file) {
        return inspect(&path, logger);
    }
    for candidate in candidates(home) {
        if candidate.is_file() {
            return inspect(&candidate, logger);
        }
    }
    if let Some(path) = which_agy() {
        return inspect(&path, logger);
    }
    AgyInfo {
        installed: false,
        path: None,
        version: None,
        logged_in: false,
        warning: Some("没有找到 agy。安装 Antigravity 桌面端不会自动安装 CLI。".into()),
    }
}

pub fn inspect(path: &Path, logger: &AppLogger) -> AgyInfo {
    let version = command_output(path, &["--version"], &[]);
    let logged_in = login_status(path, &[]);
    logger.log("INFO", "检测到 agy。", Some(&path.to_string_lossy()));
    AgyInfo {
        installed: true,
        path: Some(path.to_string_lossy().into_owned()),
        version,
        logged_in,
        warning: None,
    }
}

pub fn install_with_proxy(
    home: &Path,
    config: &CodexProxyConfig,
    logger: &AppLogger,
) -> ActionResult {
    let environment = match cli_launch_environment(config) {
        Ok(value) => value,
        Err(message) => {
            return ActionResult {
                success: false,
                message,
            }
        }
    };
    if detect(None, home, logger).installed {
        return ActionResult {
            success: true,
            message: "agy 已经安装。可以直接用代理登录。".into(),
        };
    }
    logger.log("INFO", "准备通过当前代理安装官方 agy。", None);
    match run_official_installer(&environment) {
        Ok(output) => {
            let info = detect(None, home, logger);
            if info.installed {
                ActionResult {
                    success: true,
                    message: format!(
                        "agy 已通过代理安装{}。接下来会打开代理登录。",
                        info.version
                            .as_deref()
                            .map(|version| format!("（{version}）"))
                            .unwrap_or_default()
                    ),
                }
            } else {
                ActionResult {
                    success: false,
                    message: format!(
                        "安装脚本已执行，但仍未找到 agy。{}",
                        summarize_output(&output)
                    ),
                }
            }
        }
        Err(message) => ActionResult {
            success: false,
            message,
        },
    }
}

pub fn start_login(
    info: &AgyInfo,
    config: &CodexProxyConfig,
    logger: &AppLogger,
    session: &mut Option<LoginSession>,
) -> AgyLoginStart {
    let Some(path) = info.path.as_deref() else {
        return AgyLoginStart {
            success: false,
            message: "没有找到 agy，无法登录。请先安装 Antigravity CLI。".into(),
            url: None,
        };
    };
    let environment = match cli_launch_environment(config) {
        Ok(value) => value,
        Err(message) => {
            return AgyLoginStart {
                success: false,
                message,
                url: None,
            }
        }
    };
    if let Some(mut previous) = session.take() {
        let _ = previous.child.kill();
    }
    logger.log(
        "INFO",
        "准备生成 agy 登录链接，不打开默认浏览器。",
        Some(path),
    );
    match spawn_login_session(path, &environment) {
        Ok(login) => {
            let url = login.url.clone();
            *session = Some(login);
            AgyLoginStart {
                success: true,
                message: "已生成登录链接。请复制到你想用的浏览器打开，完成后把授权码贴回启动器。"
                    .into(),
                url: Some(url),
            }
        }
        Err(message) => AgyLoginStart {
            success: false,
            message,
            url: None,
        },
    }
}

pub fn launch_terminal(
    info: &AgyInfo,
    config: &CodexProxyConfig,
    logger: &AppLogger,
) -> ActionResult {
    let Some(path) = info.path.as_deref() else {
        return ActionResult {
            success: false,
            message: "没有找到 agy，无法启动。请先安装 Antigravity CLI。".into(),
        };
    };
    if !config.enabled {
        return ActionResult {
            success: false,
            message: "请先启用代理，再用启动器启动 agy。".into(),
        };
    }
    let environment = match cli_launch_environment(config) {
        Ok(value) => value,
        Err(message) => {
            return ActionResult {
                success: false,
                message,
            }
        }
    };
    logger.log("INFO", "准备用启动器代理打开 agy 终端。", Some(path));
    match open_agy_terminal(path, &environment) {
        Ok(()) => ActionResult {
            success: true,
            message: if info.logged_in {
                "已打开带启动器代理的 agy 终端，时区为新加坡。请保持代理启动器运行。".into()
            } else {
                "已打开带启动器代理的 agy 终端，但 agy 尚未登录。请先在启动器中完成登录。".into()
            },
        },
        Err(message) => ActionResult {
            success: false,
            message,
        },
    }
}

pub fn submit_login_code(
    code: &str,
    session: &mut Option<LoginSession>,
    info: &AgyInfo,
    config: &CodexProxyConfig,
) -> ActionResult {
    let code = code.trim();
    if code.is_empty() {
        return ActionResult {
            success: false,
            message: "请先粘贴授权码或完整回调链接。".into(),
        };
    }
    let Some(login) = session.as_mut() else {
        return ActionResult {
            success: false,
            message: "当前没有进行中的登录。请先生成登录链接。".into(),
        };
    };
    if let Err(error) = writeln!(login.stdin, "{code}") {
        return ActionResult {
            success: false,
            message: format!("无法提交授权码：{error}"),
        };
    }
    let _ = login.stdin.flush();
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        match login.child.try_wait() {
            Ok(Some(status)) => {
                *session = None;
                let refreshed = refresh_status(info, Some(config));
                if refreshed.logged_in {
                    return ActionResult {
                        success: true,
                        message: "agy 已登录。".into(),
                    };
                }
                return ActionResult {
                    success: false,
                    message: format!("授权码已提交，但登录未完成（{status}）。请重新生成链接。"),
                };
            }
            Ok(None) if Instant::now() < deadline => {
                thread::sleep(Duration::from_millis(200));
            }
            Ok(None) => {
                return ActionResult {
                    success: false,
                    message: "授权码已提交，但仍在等待 agy 完成登录。请稍后检查登录状态。".into(),
                };
            }
            Err(error) => {
                return ActionResult {
                    success: false,
                    message: format!("无法确认登录结果：{error}"),
                };
            }
        }
    }
}

fn spawn_login_session(
    path: &str,
    environment: &[(String, String)],
) -> Result<LoginSession, String> {
    let mut command = login_command(path);
    command
        .envs(environment.iter().cloned())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command
        .spawn()
        .map_err(|error| format!("无法启动 agy 登录：{error}"))?;
    let stdin = child
        .stdin
        .take()
        .ok_or_else(|| "无法写入 agy 登录进程。".to_string())?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "无法读取 agy 登录输出。".to_string())?;
    let stderr = child.stderr.take();
    let (tx, rx) = mpsc::channel();
    let stdout_tx = tx.clone();
    thread::spawn(move || {
        let reader = BufReader::new(stdout);
        for line in reader.lines() {
            if stdout_tx.send(line.unwrap_or_default()).is_err() {
                break;
            }
        }
    });
    if let Some(stderr) = stderr {
        thread::spawn(move || {
            let reader = BufReader::new(stderr);
            for line in reader.lines() {
                if tx.send(line.unwrap_or_default()).is_err() {
                    break;
                }
            }
        });
    } else {
        drop(tx);
    }
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut transcript = String::new();
    let mut url = None;
    while Instant::now() < deadline {
        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(line) => {
                transcript.push_str(&line);
                transcript.push('\n');
                if url.is_none() {
                    url = extract_login_url(&line);
                }
                if url.is_some()
                    && transcript
                        .to_ascii_lowercase()
                        .contains("paste the authorization code")
                {
                    break;
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if let Ok(Some(_)) = child.try_wait() {
                    break;
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    let Some(url) = url else {
        let _ = child.kill();
        return Err(format!(
            "没有拿到登录链接。{}",
            summarize_output(&transcript)
        ));
    };
    Ok(LoginSession { child, stdin, url })
}

fn login_command(path: &str) -> Command {
    #[cfg(target_os = "macos")]
    {
        let mut command = Command::new("/usr/bin/script");
        command.args(["-q", "/dev/null", path, "login", "--no-browser"]);
        command
    }
    #[cfg(not(target_os = "macos"))]
    {
        let mut command = Command::new(path);
        command.args(["login", "--no-browser"]);
        command
    }
}

fn extract_login_url(text: &str) -> Option<String> {
    text.split_whitespace()
        .find(|part| part.starts_with("https://"))
        .map(|part| {
            part.trim_matches(|ch| ch == '\r' || ch == '"' || ch == '\'')
                .to_string()
        })
}

pub fn install_progress(home: &Path) -> AgyInstallProgress {
    let staging = home.join(".cache/antigravity/staging/agy.tar.gz");
    let installed = home.join(".local/bin/agy").is_file();
    let downloaded = std::fs::metadata(&staging)
        .map(|meta| meta.len())
        .unwrap_or(0);
    if installed && downloaded == 0 {
        return AgyInstallProgress {
            active: false,
            stage: "done".into(),
            detail: "agy 已安装到 ~/.local/bin/agy。".into(),
            downloaded_bytes: 0,
            total_bytes: None,
            percent: Some(100),
        };
    }
    if downloaded > 0 {
        return AgyInstallProgress {
            active: true,
            stage: "download".into(),
            detail: format!(
                "正在通过代理下载 agy 安装包：已下载 {}",
                format_bytes(downloaded)
            ),
            downloaded_bytes: downloaded,
            total_bytes: None,
            percent: None,
        };
    }
    if std::env::temp_dir()
        .join("antigravity-cli-install.sh")
        .is_file()
    {
        return AgyInstallProgress {
            active: true,
            stage: "prepare".into(),
            detail: "安装脚本已下载，正在准备安装。".into(),
            downloaded_bytes: 0,
            total_bytes: None,
            percent: Some(8),
        };
    }
    AgyInstallProgress {
        active: false,
        stage: "idle".into(),
        detail: "当前没有进行中的 agy 安装。".into(),
        downloaded_bytes: 0,
        total_bytes: None,
        percent: None,
    }
}

fn format_bytes(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

pub fn refresh_status(info: &AgyInfo, config: Option<&CodexProxyConfig>) -> AgyInfo {
    let Some(path) = info.path.as_deref() else {
        return info.clone();
    };
    let environment = config
        .and_then(|value| cli_launch_environment(value).ok())
        .unwrap_or_else(|| with_singapore_timezone(Vec::new()));
    AgyInfo {
        installed: true,
        path: info.path.clone(),
        version: command_output(Path::new(path), &["--version"], &environment)
            .or(info.version.clone()),
        logged_in: login_status(Path::new(path), &environment),
        warning: None,
    }
}

fn candidates(home: &Path) -> Vec<PathBuf> {
    #[allow(unused_mut)]
    let mut paths = vec![home.join(".local/bin/agy")];
    #[cfg(target_os = "windows")]
    {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            paths.push(PathBuf::from(local).join("agy/bin/agy.exe"));
        }
    }
    paths
}

fn existing_file(path: &str) -> Option<PathBuf> {
    let path = PathBuf::from(path);
    path.is_file().then_some(path)
}

fn which_agy() -> Option<PathBuf> {
    let command = if cfg!(target_os = "windows") {
        Command::new("where").arg("agy").output()
    } else {
        Command::new("/usr/bin/which").arg("agy").output()
    };
    let output = command.ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(PathBuf::from)
        .filter(|path| path.is_file())
}

fn cli_launch_environment(config: &CodexProxyConfig) -> Result<Vec<(String, String)>, String> {
    Ok(with_singapore_timezone(cli_proxy_environment(config)?))
}

fn open_agy_terminal(path: &str, environment: &[(String, String)]) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let script = build_terminal_launch_script(path, environment);
        let script_path = std::env::temp_dir().join("agent-proxy-launcher-agy.command");
        std::fs::write(&script_path, script)
            .map_err(|error| format!("无法写入 agy 启动脚本：{error}"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&script_path, std::fs::Permissions::from_mode(0o700))
                .map_err(|error| format!("无法设置 agy 启动脚本权限：{error}"))?;
        }
        let status = Command::new("/usr/bin/open")
            .args(["-a", "Terminal"])
            .arg(&script_path)
            .status()
            .map_err(|error| format!("无法打开终端启动 agy：{error}"))?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("打开终端启动 agy 失败：{status}"))
        }
    }
    #[cfg(target_os = "windows")]
    {
        let mut command = Command::new("cmd.exe");
        command.args(["/C", "start", "agy", "cmd.exe", "/K", path]);
        command.envs(environment.iter().cloned());
        command
            .spawn()
            .map(|_| ())
            .map_err(|error| format!("无法打开终端启动 agy：{error}"))
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = (path, environment);
        Err("当前系统暂不支持从启动器打开 agy 终端。".into())
    }
}

#[cfg(target_os = "macos")]
pub fn build_terminal_launch_script(path: &str, environment: &[(String, String)]) -> String {
    let mut lines = vec![
        "#!/bin/zsh".into(),
        "set -euo pipefail".into(),
        "cd \"$HOME\"".into(),
        "echo '代理启动器：本次 agy 使用启动器代理，时区 Asia/Singapore。'".into(),
        "echo '请保持代理启动器运行。关闭启动器后，这个终端里的代理会失效。'".into(),
        String::new(),
    ];
    for (name, value) in environment {
        lines.push(format!("export {name}={}", shell_quote(value)));
    }
    lines.push(format!("exec {}", shell_quote(path)));
    format!("{}\n", lines.join("\n"))
}

fn command_output(path: &Path, args: &[&str], environment: &[(String, String)]) -> Option<String> {
    let output = Command::new(path)
        .args(args)
        .envs(environment.iter().cloned())
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if text.is_empty() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        (!stderr.is_empty()).then_some(stderr)
    } else {
        Some(text.lines().next().unwrap_or(&text).to_string())
    }
}

fn login_status(path: &Path, environment: &[(String, String)]) -> bool {
    Command::new(path)
        .args(["login", "--status"])
        .envs(environment.iter().cloned())
        .status()
        .is_ok_and(|status| status.success())
}

fn run_official_installer(environment: &[(String, String)]) -> Result<String, String> {
    #[cfg(not(target_os = "windows"))]
    {
        let script_path = std::env::temp_dir().join("antigravity-cli-install.sh");
        let proxy = environment
            .iter()
            .find(|(name, _)| name == "HTTPS_PROXY" || name == "HTTP_PROXY")
            .map(|(_, value)| value.as_str())
            .unwrap_or("");
        let mut download = Command::new("/usr/bin/curl");
        download.args([
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--max-time",
            "60",
            "--output",
        ]);
        download.arg(&script_path);
        if !proxy.is_empty() {
            download.args(["--proxy", proxy]);
        }
        download.arg("https://antigravity.google/cli/install.sh");
        let download_output = download
            .output()
            .map_err(|error| format!("无法下载 agy 安装脚本：{error}"))?;
        if !download_output.status.success() {
            return Err(format!(
                "通过代理下载 agy 安装脚本失败：{}",
                String::from_utf8_lossy(&download_output.stderr).trim()
            ));
        }
        let mut install = Command::new("/bin/bash");
        install.arg(&script_path);
        install.envs(environment.iter().cloned());
        let output = install
            .output()
            .map_err(|error| format!("无法运行 agy 安装脚本：{error}"))?;
        let text = combined_output(&output.stdout, &output.stderr);
        let _ = std::fs::remove_file(&script_path);
        if output.status.success() {
            Ok(text)
        } else {
            Err(format!("agy 安装失败：{}", summarize_output(&text)))
        }
    }
    #[cfg(target_os = "windows")]
    {
        let mut command = Command::new("powershell.exe");
        command.args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "irm https://antigravity.google/cli/install.ps1 | iex",
        ]);
        command.envs(environment.iter().cloned());
        let output = command
            .output()
            .map_err(|error| format!("无法运行 agy 安装脚本：{error}"))?;
        let text = combined_output(&output.stdout, &output.stderr);
        if output.status.success() {
            Ok(text)
        } else {
            Err(format!("agy 安装失败：{}", summarize_output(&text)))
        }
    }
}

fn combined_output(stdout: &[u8], stderr: &[u8]) -> String {
    let mut text = String::from_utf8_lossy(stdout).into_owned();
    let err = String::from_utf8_lossy(stderr);
    if !err.trim().is_empty() {
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(err.trim());
    }
    text
}

fn summarize_output(text: &str) -> String {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        "没有更多输出。".into()
    } else {
        trimmed
            .chars()
            .rev()
            .take(400)
            .collect::<String>()
            .chars()
            .rev()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_login_url_from_prompt() {
        let line = "  https://accounts.google.com/o/oauth2/auth?client_id=demo&state=abc";
        assert_eq!(
            extract_login_url(line).as_deref(),
            Some("https://accounts.google.com/o/oauth2/auth?client_id=demo&state=abc")
        );
    }

    #[test]
    fn missing_agy_is_not_fatal() {
        let logger = AppLogger::new(&std::env::temp_dir().join("agy-detect-test"));
        let info = detect(Some("/definitely/missing/agy"), Path::new("/tmp"), &logger);
        if !Path::new("/definitely/missing/agy").is_file() && which_agy().is_none() {
            assert!(!info.installed);
        }
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn builds_proxy_terminal_script() {
        let script = build_terminal_launch_script(
            "/Users/test/.local/bin/agy",
            &[
                ("HTTPS_PROXY".into(), "http://127.0.0.1:54043".into()),
                ("TZ".into(), "Asia/Singapore".into()),
            ],
        );
        assert!(script.contains("export HTTPS_PROXY='http://127.0.0.1:54043'"));
        assert!(script.contains("export TZ='Asia/Singapore'"));
        assert!(script.contains("exec '/Users/test/.local/bin/agy'"));
        assert!(!script.contains("Proxy-Authorization"));
    }
}
