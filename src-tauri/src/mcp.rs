use std::env;
use std::fs;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use serde_json::{json, Value};

const PROTOCOL_VERSION: &str = "2024-11-05";

#[derive(Clone, Copy)]
enum Bridge {
    Agy,
    Codex,
}

pub fn run_stdio() -> Result<(), String> {
    run_bridge(Bridge::Agy)
}

pub fn run_stdio_codex() -> Result<(), String> {
    run_bridge(Bridge::Codex)
}

fn run_bridge(bridge: Bridge) -> Result<(), String> {
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    for line in stdin.lock().lines() {
        let line = line.map_err(|error| error.to_string())?;
        if line.trim().is_empty() {
            continue;
        }
        let request: Value = serde_json::from_str(&line).map_err(|error| error.to_string())?;
        if request.get("method").and_then(Value::as_str) == Some("notifications/initialized") {
            continue;
        }
        if request.get("id").is_none() {
            continue;
        }
        let response = handle(bridge, &request);
        writeln!(stdout, "{response}").map_err(|error| error.to_string())?;
        stdout.flush().map_err(|error| error.to_string())?;
    }
    Ok(())
}

fn handle(bridge: Bridge, request: &Value) -> Value {
    let id = request.get("id").cloned().unwrap_or(Value::Null);
    let method = request.get("method").and_then(Value::as_str).unwrap_or("");
    match method {
        "initialize" => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "protocolVersion": PROTOCOL_VERSION,
                "capabilities": { "tools": {} },
                "serverInfo": {
                    "name": match bridge {
                        Bridge::Agy => "agy-bridge",
                        Bridge::Codex => "codex-bridge",
                    },
                    "version": env!("CARGO_PKG_VERSION")
                }
            }
        }),
        "ping" => json!({ "jsonrpc": "2.0", "id": id, "result": {} }),
        "tools/list" => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": { "tools": tools(bridge) }
        }),
        "tools/call" => {
            let params = request.get("params").cloned().unwrap_or(json!({}));
            match call_tool(bridge, &params) {
                Ok(text) => json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "content": [{ "type": "text", "text": text }],
                        "isError": false
                    }
                }),
                Err(text) => json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "content": [{ "type": "text", "text": text }],
                        "isError": true
                    }
                }),
            }
        }
        _ => json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": -32601, "message": format!("unknown method: {method}") }
        }),
    }
}

fn tools(bridge: Bridge) -> Value {
    match bridge {
        Bridge::Agy => json!([
            {
                "name": "agy_status",
                "description": "检查本机 agy 是否可用、版本、登录状态，以及当前可用模型和 effort。调用 agy_delegate 前先看这里。",
                "inputSchema": { "type": "object", "properties": {} }
            },
            {
                "name": "agy_delegate",
                "description": "把任务交给本机已登录的 Antigravity CLI（agy）执行，并返回结果。默认只读规划；需要改文件时把 mode 设为 accept-edits。model 和 effort 按 agy_status 返回的当前目录填写，不要写死旧型号。",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "prompt": { "type": "string", "description": "交给 Antigravity 的任务说明" },
                        "cwd": { "type": "string", "description": "任务工作目录，默认当前目录" },
                        "mode": { "type": "string", "description": "plan 或 accept-edits，默认 plan" },
                        "model": { "type": "string", "description": "agy 模型 slug，先通过 agy_status 查看当前可用值" },
                        "effort": { "type": "string", "description": "推理强度，例如 none、low、medium、high、xhigh、max" }
                    },
                    "required": ["prompt"]
                }
            }
        ]),
        Bridge::Codex => json!([
            {
                "name": "codex_status",
                "description": "检查本机 Codex CLI 是否可用、登录状态、当前代理，以及当前可用模型和 effort。调用 codex_delegate 前先看这里。luna light 对应当前目录里的 gpt-6-luna + low。",
                "inputSchema": { "type": "object", "properties": {} }
            },
            {
                "name": "codex_delegate",
                "description": "把任务交给本机已登录的 Codex CLI 执行，并返回结果。默认只读；需要改文件时把 mode 设为 workspace-write。model 和 effort 按 codex_status 返回的当前目录填写。luna light 请传 model=gpt-6-luna、effort=low。",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "prompt": { "type": "string", "description": "交给 Codex 的任务说明" },
                        "cwd": { "type": "string", "description": "任务工作目录，默认当前目录" },
                        "mode": { "type": "string", "description": "read-only 或 workspace-write，默认 read-only" },
                        "model": { "type": "string", "description": "Codex 模型 slug，或 luna light 这类别名。先通过 codex_status 查看当前可用值" },
                        "effort": { "type": "string", "description": "推理强度，例如 low、medium、high、xhigh、max" }
                    },
                    "required": ["prompt"]
                }
            }
        ]),
    }
}

fn call_tool(bridge: Bridge, params: &Value) -> Result<String, String> {
    let name = params.get("name").and_then(Value::as_str).unwrap_or("");
    let arguments = params.get("arguments").cloned().unwrap_or(json!({}));
    match (bridge, name) {
        (Bridge::Agy, "agy_status") => Ok(status_text()),
        (Bridge::Agy, "agy_delegate") => delegate(&arguments),
        (Bridge::Codex, "codex_status") => Ok(codex_status_text()),
        (Bridge::Codex, "codex_delegate") => codex_delegate(&arguments),
        _ => Err(format!("未知工具：{name}")),
    }
}

fn hop_blocked() -> bool {
    env::var("CODEX_PROXY_BRIDGE_HOP").ok().as_deref() == Some("1")
}

fn argument_text<'a>(arguments: &'a Value, name: &str) -> Option<&'a str> {
    arguments
        .get(name)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

fn resolve_codex_model_effort(
    model: Option<&str>,
    effort: Option<&str>,
) -> (Option<String>, Option<String>) {
    let Some(model) = model else {
        return (None, effort.map(ToOwned::to_owned));
    };
    let normalized = model
        .trim()
        .to_ascii_lowercase()
        .replace(['_', ' '], "-");
    let luna_light = matches!(
        normalized.as_str(),
        "luna-light" | "luna" | "gpt-6-luna-light" | "gpt-5.6-luna-light"
    ) || (normalized.contains("luna") && normalized.contains("light"));
    if luna_light {
        let slug = if normalized.contains("5.6") {
            "gpt-5.6-luna"
        } else {
            "gpt-6-luna"
        };
        return (
            Some(slug.into()),
            Some(effort.unwrap_or("low").to_string()),
        );
    }
    (Some(model.trim().to_string()), effort.map(ToOwned::to_owned))
}

fn home_dir() -> Option<PathBuf> {
    env::var_os("HOME")
        .or_else(|| env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

fn codex_model_catalog(codex_bin: &Path) -> String {
    if let Some(home) = home_dir() {
        let cache = home.join(".codex/models_cache.json");
        if let Ok(text) = fs::read_to_string(cache) {
            if let Ok(value) = serde_json::from_str::<Value>(&text) {
                let rendered = render_codex_models(&value);
                if !rendered.is_empty() {
                    return rendered;
                }
            }
        }
    }
    Command::new(codex_bin)
        .args(["debug", "models"])
        .output()
        .ok()
        .and_then(|output| serde_json::from_slice::<Value>(&output.stdout).ok())
        .map(|value| render_codex_models(&value))
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| "当前没有读到 Codex 模型目录。".into())
}

fn render_codex_models(value: &Value) -> String {
    let models = value
        .get("models")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    models
        .iter()
        .filter_map(|model| {
            let slug = model.get("slug").and_then(Value::as_str)?;
            let name = model
                .get("display_name")
                .and_then(Value::as_str)
                .unwrap_or(slug);
            let efforts = model
                .get("supported_reasoning_levels")
                .and_then(Value::as_array)
                .map(|levels| {
                    levels
                        .iter()
                        .filter_map(|level| level.get("effort").and_then(Value::as_str))
                        .collect::<Vec<_>>()
                        .join(",")
                })
                .unwrap_or_default();
            Some(format!("- {slug} ({name}); effort: {efforts}"))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn agy_model_catalog(agy_bin: &Path) -> String {
    Command::new(agy_bin)
        .arg("models")
        .output()
        .ok()
        .map(|output| {
            String::from_utf8_lossy(&output.stdout)
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty() && !line.starts_with("Fetching"))
                .map(|line| format!("- {line}"))
                .collect::<Vec<_>>()
                .join("\n")
        })
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| "当前没有读到 agy 模型目录。".into())
}

fn agy_bin() -> Result<PathBuf, String> {
    if let Ok(path) = env::var("AGY_BIN") {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Ok(path);
        }
    }
    if let Some(home) = env::var_os("HOME").or_else(|| env::var_os("USERPROFILE")) {
        let candidate = PathBuf::from(home).join(".local/bin/agy");
        if candidate.is_file() {
            return Ok(candidate);
        }
        #[cfg(target_os = "windows")]
        {
            let candidate = PathBuf::from(env::var_os("LOCALAPPDATA").unwrap_or_default())
                .join("agy/bin/agy.exe");
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }
    Err("没有找到 agy。请先安装 Antigravity CLI，并在启动器中完成代理登录。".into())
}

fn status_text() -> String {
    match agy_bin() {
        Ok(path) => {
            let version = Command::new(&path)
                .arg("--version")
                .output()
                .ok()
                .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string())
                .filter(|value| !value.is_empty())
                .unwrap_or_else(|| "未知版本".into());
            let logged_in = Command::new(&path)
                .args(["login", "--status"])
                .status()
                .is_ok_and(|status| status.success());
            format!(
                "agy: {}\nversion: {version}\nlogged_in: {logged_in}\nproxy: {}\nmodels:\n{}",
                path.display(),
                env::var("HTTPS_PROXY")
                    .or_else(|_| env::var("HTTP_PROXY"))
                    .unwrap_or_else(|_| "未设置".into()),
                agy_model_catalog(&path)
            )
        }
        Err(message) => message,
    }
}

fn delegate(arguments: &Value) -> Result<String, String> {
    if hop_blocked() {
        return Err("已阻止协作互相调用，避免 Codex 和 agy 来回派发任务。".into());
    }
    let prompt = arguments
        .get("prompt")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| "prompt 不能为空。".to_string())?;
    let path = agy_bin()?;
    let logged_in = Command::new(&path)
        .args(["login", "--status"])
        .status()
        .is_ok_and(|status| status.success());
    if !logged_in {
        return Err("agy 尚未登录。请先在启动器中用代理执行 agy login。".into());
    }
    let mut command = Command::new(&path);
    command.args(["-p", prompt, "--output-format", "text"]);
    command.env("TZ", "Asia/Singapore");
    command.env("CODEX_PROXY_BRIDGE_HOP", "1");
    if let Some(cwd) = arguments.get("cwd").and_then(Value::as_str) {
        command.current_dir(cwd);
    }
    if arguments.get("mode").and_then(Value::as_str) == Some("accept-edits") {
        command.args(["--mode", "accept-edits"]);
    }
    if let Some(model) = argument_text(arguments, "model") {
        command.args(["--model", model]);
    }
    if let Some(effort) = argument_text(arguments, "effort") {
        command.args(["--effort", effort]);
    }
    let output = command
        .output()
        .map_err(|error| format!("无法启动 agy：{error}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if output.status.success() {
        Ok(if stdout.is_empty() { stderr } else { stdout })
    } else {
        Err(if stderr.is_empty() {
            format!("agy 退出失败：{}", output.status)
        } else {
            stderr
        })
    }
}

fn codex_bin() -> Result<PathBuf, String> {
    if let Ok(path) = env::var("CODEX_BIN") {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Ok(path);
        }
    }
    let home = env::var_os("HOME")
        .or_else(|| env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .ok_or_else(|| "无法定位用户主目录。".to_string())?;
    crate::detector::detect_codex_cli(
        &crate::types::CodexAppInfo {
            platform: {
                #[cfg(target_os = "macos")]
                {
                    crate::types::AppPlatform::Macos
                }
                #[cfg(target_os = "windows")]
                {
                    crate::types::AppPlatform::Windows
                }
            },
            installed: false,
            app_path: None,
            executable_path: None,
            bundle_id: None,
            version: None,
            is_electron: false,
            runtime_type: crate::types::CodexRuntimeType::Unknown,
            proxy_switch_compatible: false,
            is_running: false,
            pid_list: Vec::new(),
            warning: None,
        },
        &home,
    )
    .ok_or_else(|| "没有找到 Codex CLI。请先安装 Codex 桌面端。".into())
}

fn codex_logged_in(path: &PathBuf) -> bool {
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

fn codex_status_text() -> String {
    match codex_bin() {
        Ok(path) => {
            let version = Command::new(&path)
                .arg("--version")
                .output()
                .ok()
                .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string())
                .filter(|value| !value.is_empty())
                .unwrap_or_else(|| "未知版本".into());
            format!(
                "codex: {}\nversion: {version}\nlogged_in: {}\nproxy: {}\nmodels:\n{}",
                path.display(),
                codex_logged_in(&path),
                env::var("HTTPS_PROXY")
                    .or_else(|_| env::var("HTTP_PROXY"))
                    .unwrap_or_else(|_| "未设置".into()),
                codex_model_catalog(&path)
            )
        }
        Err(message) => message,
    }
}

fn codex_delegate(arguments: &Value) -> Result<String, String> {
    if hop_blocked() {
        return Err("已阻止协作互相调用，避免 Codex 和 agy 来回派发任务。".into());
    }
    let prompt = arguments
        .get("prompt")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| "prompt 不能为空。".to_string())?;
    let path = codex_bin()?;
    if !codex_logged_in(&path) {
        return Err("Codex 尚未登录。请先打开 Codex 桌面端完成登录。".into());
    }
    let sandbox = match arguments.get("mode").and_then(Value::as_str) {
        Some("workspace-write") => "workspace-write",
        _ => "read-only",
    };
    let (model, effort) = resolve_codex_model_effort(
        argument_text(arguments, "model"),
        argument_text(arguments, "effort"),
    );
    let mut command = Command::new(&path);
    command.args(["exec", "--sandbox", sandbox, "--skip-git-repo-check"]);
    if let Some(cwd) = arguments.get("cwd").and_then(Value::as_str) {
        command.args(["--cd", cwd]);
    }
    if let Some(model) = model.as_deref() {
        command.args(["--model", model]);
    }
    if let Some(effort) = effort.as_deref() {
        command.args(["--effort", effort]);
    }
    command.arg(prompt);
    command.env("TZ", "Asia/Singapore");
    command.env("CODEX_PROXY_BRIDGE_HOP", "1");
    let output = command
        .output()
        .map_err(|error| format!("无法启动 Codex：{error}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if output.status.success() {
        Ok(if stdout.is_empty() { stderr } else { stdout })
    } else {
        Err(if stderr.is_empty() {
            format!("Codex 退出失败：{}", output.status)
        } else {
            stderr
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_tools_and_initializes() {
        let init = handle(
            Bridge::Agy,
            &json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
        );
        assert_eq!(init["result"]["serverInfo"]["name"], "agy-bridge");
        let listed = handle(
            Bridge::Agy,
            &json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
        );
        assert_eq!(listed["result"]["tools"][1]["name"], "agy_delegate");
    }

    #[test]
    fn lists_codex_bridge_tools() {
        let init = handle(
            Bridge::Codex,
            &json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
        );
        assert_eq!(init["result"]["serverInfo"]["name"], "codex-bridge");
        let listed = handle(
            Bridge::Codex,
            &json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
        );
        assert_eq!(listed["result"]["tools"][1]["name"], "codex_delegate");
        assert_eq!(
            listed["result"]["tools"][1]["inputSchema"]["properties"]["model"]["type"],
            "string"
        );
    }

    #[test]
    fn resolves_luna_light_alias() {
        assert_eq!(
            resolve_codex_model_effort(Some("luna light"), None),
            (Some("gpt-6-luna".into()), Some("low".into()))
        );
        assert_eq!(
            resolve_codex_model_effort(Some("gpt-6-luna"), Some("medium")),
            (Some("gpt-6-luna".into()), Some("medium".into()))
        );
    }
}
