use std::path::Path;
use std::process::Command;

use crate::core::{cli_proxy_environment, with_singapore_timezone};
use crate::detector;
use crate::logger::AppLogger;
use crate::types::{ActionResult, CodexAppInfo, CodexCliInfo, CodexProxyConfig};

#[cfg(target_os = "macos")]
use crate::core::shell_quote;

pub fn inspect(app: &CodexAppInfo, home: &Path, logger: &AppLogger) -> CodexCliInfo {
    let Some(path) = detector::detect_codex_cli(app, home) else {
        return CodexCliInfo {
            installed: false,
            path: None,
            version: None,
            logged_in: false,
            bundled: false,
            warning: Some(
                "没有找到 Codex CLI。可安装桌面端自带的 CLI，或通过代理安装独立 CLI。".into(),
            ),
        };
    };
    logger.log("INFO", "检测到 Codex CLI。", Some(&path.to_string_lossy()));
    CodexCliInfo {
        installed: true,
        path: Some(path.to_string_lossy().into_owned()),
        version: command_output(&path, &["--version"]),
        logged_in: login_status(&path),
        bundled: is_bundled(&path),
        warning: None,
    }
}

pub fn install_with_proxy(
    app: &CodexAppInfo,
    home: &Path,
    config: &CodexProxyConfig,
    logger: &AppLogger,
) -> ActionResult {
    if inspect(app, home, logger).installed {
        return ActionResult {
            success: true,
            message: "Codex CLI 已经可用。".into(),
        };
    }
    let environment = match launch_environment(config) {
        Ok(value) => value,
        Err(message) => {
            return ActionResult {
                success: false,
                message,
            }
        }
    };
    logger.log("INFO", "准备通过当前代理安装官方 Codex CLI。", None);
    match run_official_installer(&environment) {
        Ok(_) => {
            let info = inspect(app, home, logger);
            if info.installed {
                ActionResult {
                    success: true,
                    message: format!(
                        "Codex CLI 已通过代理安装{}。",
                        info.version
                            .as_deref()
                            .map(|version| format!("（{version}）"))
                            .unwrap_or_default()
                    ),
                }
            } else {
                ActionResult {
                    success: false,
                    message: "安装脚本已执行，但仍未找到 Codex CLI。".into(),
                }
            }
        }
        Err(message) => ActionResult {
            success: false,
            message,
        },
    }
}

pub fn launch_terminal(
    info: &CodexCliInfo,
    config: &CodexProxyConfig,
    logger: &AppLogger,
) -> ActionResult {
    let Some(path) = info.path.as_deref() else {
        return ActionResult {
            success: false,
            message: "没有找到 Codex CLI，无法启动。".into(),
        };
    };
    if !config.enabled {
        return ActionResult {
            success: false,
            message: "请先启用代理，再用启动器启动 Codex CLI。".into(),
        };
    }
    let environment = match launch_environment(config) {
        Ok(value) => value,
        Err(message) => {
            return ActionResult {
                success: false,
                message,
            }
        }
    };
    logger.log("INFO", "准备用启动器代理打开 Codex CLI 终端。", Some(path));
    match open_terminal(path, &environment, "codex") {
        Ok(()) => ActionResult {
            success: true,
            message: if info.logged_in {
                "已打开带启动器代理的 Codex CLI 终端。请保持代理启动器运行。".into()
            } else {
                "已打开带启动器代理的 Codex CLI 终端，但尚未登录。请在该终端执行 codex login。"
                    .into()
            },
        },
        Err(message) => ActionResult {
            success: false,
            message,
        },
    }
}

pub fn launch_login(
    info: &CodexCliInfo,
    config: &CodexProxyConfig,
    logger: &AppLogger,
) -> ActionResult {
    let Some(path) = info.path.as_deref() else {
        return ActionResult {
            success: false,
            message: "没有找到 Codex CLI，无法登录。".into(),
        };
    };
    let environment = match launch_environment(config) {
        Ok(value) => value,
        Err(message) => {
            return ActionResult {
                success: false,
                message,
            }
        }
    };
    logger.log("INFO", "准备用启动器代理打开 Codex CLI 登录。", Some(path));
    match open_terminal_with_args(path, &environment, "codex-login", &["login"]) {
        Ok(()) => ActionResult {
            success: true,
            message: "已打开 Codex CLI 登录终端。完成后请回到启动器检查登录状态。".into(),
        },
        Err(message) => ActionResult {
            success: false,
            message,
        },
    }
}

fn launch_environment(config: &CodexProxyConfig) -> Result<Vec<(String, String)>, String> {
    Ok(with_singapore_timezone(cli_proxy_environment(config)?))
}

fn is_bundled(path: &Path) -> bool {
    path.to_string_lossy().contains("codex-cli")
}

fn command_output(path: &Path, args: &[&str]) -> Option<String> {
    let output = Command::new(path).args(args).output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if text.is_empty() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        (!stderr.is_empty()).then_some(stderr)
    } else {
        Some(text.lines().next().unwrap_or(&text).to_string())
    }
}

fn login_status(path: &Path) -> bool {
    Command::new(path)
        .args(["login", "status"])
        .output()
        .ok()
        .is_some_and(|output| {
            let text = format!(
                "{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            )
            .to_ascii_lowercase();
            output.status.success() && text.contains("logged in")
        })
}

fn run_official_installer(environment: &[(String, String)]) -> Result<(), String> {
    #[cfg(not(target_os = "windows"))]
    {
        let script_path = std::env::temp_dir().join("codex-cli-install.sh");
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
        download.arg("https://chatgpt.com/codex/install.sh");
        let download_output = download
            .output()
            .map_err(|error| format!("无法下载 Codex CLI 安装脚本：{error}"))?;
        if !download_output.status.success() {
            return Err(format!(
                "通过代理下载 Codex CLI 安装脚本失败：{}",
                String::from_utf8_lossy(&download_output.stderr).trim()
            ));
        }
        let mut install = Command::new("/bin/bash");
        install.arg(&script_path);
        install.env("CODEX_NON_INTERACTIVE", "true");
        install.envs(environment.iter().cloned());
        let output = install
            .output()
            .map_err(|error| format!("无法运行 Codex CLI 安装脚本：{error}"))?;
        let _ = std::fs::remove_file(&script_path);
        if output.status.success() {
            Ok(())
        } else {
            Err(format!(
                "Codex CLI 安装失败：{}",
                String::from_utf8_lossy(&output.stderr).trim()
            ))
        }
    }
    #[cfg(target_os = "windows")]
    {
        let mut command = Command::new("powershell.exe");
        command.args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "irm https://chatgpt.com/codex/install.ps1 | iex",
        ]);
        command.env("CODEX_NON_INTERACTIVE", "true");
        command.envs(environment.iter().cloned());
        let output = command
            .output()
            .map_err(|error| format!("无法运行 Codex CLI 安装脚本：{error}"))?;
        if output.status.success() {
            Ok(())
        } else {
            Err(format!(
                "Codex CLI 安装失败：{}",
                String::from_utf8_lossy(&output.stderr).trim()
            ))
        }
    }
}

fn open_terminal(path: &str, environment: &[(String, String)], name: &str) -> Result<(), String> {
    open_terminal_with_args(path, environment, name, &[])
}

fn open_terminal_with_args(
    path: &str,
    environment: &[(String, String)],
    name: &str,
    args: &[&str],
) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let script = build_terminal_launch_script(path, environment, args);
        let script_path = std::env::temp_dir().join(format!("agent-proxy-launcher-{name}.command"));
        std::fs::write(&script_path, script)
            .map_err(|error| format!("无法写入 Codex CLI 启动脚本：{error}"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&script_path, std::fs::Permissions::from_mode(0o700))
                .map_err(|error| format!("无法设置 Codex CLI 启动脚本权限：{error}"))?;
        }
        let status = Command::new("/usr/bin/open")
            .args(["-a", "Terminal"])
            .arg(&script_path)
            .status()
            .map_err(|error| format!("无法打开终端启动 Codex CLI：{error}"))?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("打开终端启动 Codex CLI 失败：{status}"))
        }
    }
    #[cfg(target_os = "windows")]
    {
        let mut command = Command::new("cmd.exe");
        command.args(["/C", "start", "codex", "cmd.exe", "/K", path]);
        command.args(args);
        command.envs(environment.iter().cloned());
        command
            .spawn()
            .map(|_| ())
            .map_err(|error| format!("无法打开终端启动 Codex CLI：{error}"))
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = (path, environment, name, args);
        Err("当前系统暂不支持从启动器打开 Codex CLI 终端。".into())
    }
}

#[cfg(target_os = "macos")]
fn build_terminal_launch_script(
    path: &str,
    environment: &[(String, String)],
    args: &[&str],
) -> String {
    let mut lines = vec![
        "#!/bin/zsh".into(),
        "set -euo pipefail".into(),
        "cd \"$HOME\"".into(),
        "echo '代理启动器：本次 Codex CLI 使用启动器代理，时区 Asia/Singapore。'".into(),
        "echo '请保持代理启动器运行。关闭启动器后，这个终端里的代理会失效。'".into(),
        String::new(),
    ];
    for (name, value) in environment {
        lines.push(format!("export {name}={}", shell_quote(value)));
    }
    let mut command = format!("exec {}", shell_quote(path));
    for arg in args {
        command.push(' ');
        command.push_str(&shell_quote(arg));
    }
    lines.push(command);
    format!("{}\n", lines.join("\n"))
}
