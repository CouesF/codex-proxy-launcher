use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Map, Value};

use crate::core::{cli_proxy_environment, with_singapore_timezone};
use crate::detector;
use crate::types::{
    AgyInfo, CodexAppInfo, CodexProxyConfig, CollaborationFlags, CollaborationStatus,
};

const BEGIN: &str = "# BEGIN agent-proxy-launcher agy bridge";
const END: &str = "# END agent-proxy-launcher agy bridge";
const LEGACY_BEGIN: &str = "# BEGIN codex-proxy-launcher agy bridge";
const LEGACY_END: &str = "# END codex-proxy-launcher agy bridge";
const CODEX_BRIDGE: &str = "codex_bridge";

pub fn status(
    home: &Path,
    flags: CollaborationFlags,
    codex: &CodexAppInfo,
    agy: &AgyInfo,
    proxy_ready: bool,
) -> CollaborationStatus {
    let cli = detector::detect_codex_cli(codex, home);
    let forward_configured = config_path(home)
        .ok()
        .and_then(|path| fs::read_to_string(path).ok())
        .is_some_and(|text| text.contains(BEGIN) || text.contains(LEGACY_BEGIN));
    let reverse_configured = reverse_config_path(home)
        .ok()
        .and_then(|path| fs::read_to_string(path).ok())
        .is_some_and(|text| text.contains(CODEX_BRIDGE));
    let available = (codex.installed || cli.is_some()) && agy.installed;
    let mcp_configured = (!flags.codex_to_agy || forward_configured)
        && (!flags.agy_to_codex || reverse_configured)
        && flags.enabled();
    let message = if !codex.installed && cli.is_none() && !agy.installed {
        "协作需要同时具备 Codex 和 agy。".into()
    } else if !agy.installed {
        "已检测到 Codex。Antigravity 桌面端不会自动安装 agy，协作前请先安装 CLI。".into()
    } else if !codex.installed && cli.is_none() {
        "已检测到 agy。安装 Codex 桌面端后才能协作。".into()
    } else if !agy.logged_in {
        "agy 已安装但尚未登录。请先用启动器执行代理登录。".into()
    } else if flags.codex_to_agy && flags.agy_to_codex && forward_configured && reverse_configured {
        "双向协作已接通。请用本启动器重新启动 Codex 和 agy。两边互相派发时会阻止再次回叫。".into()
    } else if flags.codex_to_agy && forward_configured {
        "协作已接通：Codex 可通过 MCP 把任务交给 agy。请用本启动器重新启动 Codex。".into()
    } else if flags.agy_to_codex && reverse_configured {
        "协作已接通：agy 可通过 MCP 把任务交给 Codex。请用本启动器重新启动 agy。".into()
    } else {
        "两边都已就绪。可以单独接通一个方向，也可以同时接通双向。".into()
    };
    CollaborationStatus {
        available,
        enabled: flags.enabled(),
        codex_to_agy: flags.codex_to_agy,
        agy_to_codex: flags.agy_to_codex,
        codex_installed: codex.installed,
        codex_cli_found: cli.is_some(),
        agy_installed: agy.installed,
        agy_logged_in: agy.logged_in,
        proxy_ready,
        mcp_configured,
        forward_mcp_configured: forward_configured,
        reverse_mcp_configured: reverse_configured,
        message,
    }
}

pub fn apply(
    home: &Path,
    flags: CollaborationFlags,
    codex: &CodexAppInfo,
    agy: &AgyInfo,
    config: &CodexProxyConfig,
) -> Result<(), String> {
    if flags.codex_to_agy {
        enable_forward(home, agy, config)?;
    } else {
        disable_forward(home)?;
    }
    if flags.agy_to_codex {
        enable_reverse(home, codex, agy, config)?;
    } else {
        disable_reverse(home)?;
    }
    Ok(())
}

pub fn refresh_proxy(
    home: &Path,
    flags: CollaborationFlags,
    codex: &CodexAppInfo,
    agy: &AgyInfo,
    config: &CodexProxyConfig,
) -> Result<(), String> {
    if !flags.enabled() {
        return Ok(());
    }
    apply(home, flags, codex, agy, config)
}

fn enable_forward(home: &Path, agy: &AgyInfo, config: &CodexProxyConfig) -> Result<(), String> {
    let agy_path = agy
        .path
        .as_deref()
        .ok_or_else(|| "没有找到 agy，无法接通协作。".to_string())?;
    if !agy.logged_in {
        return Err("请先登录 agy，再接通协作。".into());
    }
    let launcher = env::current_exe().map_err(|error| format!("无法定位启动器程序：{error}"))?;
    write_forward_block(home, &launcher, agy_path, &launch_environment(config)?)
}

fn enable_reverse(
    home: &Path,
    codex: &CodexAppInfo,
    agy: &AgyInfo,
    config: &CodexProxyConfig,
) -> Result<(), String> {
    if !agy.installed {
        return Err("没有找到 agy，无法接通反向协作。".into());
    }
    if !agy.logged_in {
        return Err("请先登录 agy，再接通协作。".into());
    }
    let cli = detector::detect_codex_cli(codex, home)
        .ok_or_else(|| "没有找到 Codex CLI。请先安装 Codex 桌面端。".to_string())?;
    let launcher = env::current_exe().map_err(|error| format!("无法定位启动器程序：{error}"))?;
    write_reverse_config(home, &launcher, &cli, &launch_environment(config)?)
}

fn disable_forward(home: &Path) -> Result<(), String> {
    let path = config_path(home)?;
    if !path.exists() {
        return Ok(());
    }
    let text =
        fs::read_to_string(&path).map_err(|error| format!("无法读取 Codex 配置：{error}"))?;
    fs::write(&path, strip_block(&text)).map_err(|error| format!("无法更新 Codex 配置：{error}"))
}

fn disable_reverse(home: &Path) -> Result<(), String> {
    let path = reverse_config_path(home)?;
    if !path.exists() {
        return Ok(());
    }
    let text = fs::read_to_string(&path).unwrap_or_default();
    if text.trim().is_empty() {
        return Ok(());
    }
    let mut root: Value =
        serde_json::from_str(&text).map_err(|error| format!("无法解析 agy MCP 配置：{error}"))?;
    if let Some(servers) = root.get_mut("mcpServers").and_then(Value::as_object_mut) {
        servers.remove(CODEX_BRIDGE);
    }
    write_json(&path, &root)
}

fn launch_environment(config: &CodexProxyConfig) -> Result<Vec<(String, String)>, String> {
    if config.enabled {
        Ok(with_singapore_timezone(cli_proxy_environment(config)?))
    } else {
        Ok(with_singapore_timezone(Vec::new()))
    }
}

fn write_forward_block(
    home: &Path,
    launcher: &Path,
    agy_path: &str,
    environment: &[(String, String)],
) -> Result<(), String> {
    let path = config_path(home)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| format!("无法创建 Codex 配置目录：{error}"))?;
    }
    let current = fs::read_to_string(&path).unwrap_or_default();
    let mut block = String::from(BEGIN);
    block.push('\n');
    block.push_str("[mcp_servers.agy_bridge]\n");
    block.push_str(&format!(
        "command = {}\n",
        toml_string(&launcher.to_string_lossy())
    ));
    block.push_str("args = [\"mcp-agy\"]\n");
    block.push_str("startup_timeout_sec = 20\n");
    block.push_str(
        "env_vars = [\"HTTP_PROXY\", \"HTTPS_PROXY\", \"ALL_PROXY\", \"NO_PROXY\", \"http_proxy\", \"https_proxy\", \"all_proxy\", \"no_proxy\", \"TZ\", \"AGY_BIN\", \"CODEX_PROXY_BRIDGE_HOP\"]\n",
    );
    block.push_str("[mcp_servers.agy_bridge.env]\n");
    block.push_str(&format!("AGY_BIN = {}\n", toml_string(agy_path)));
    for (name, value) in environment {
        block.push_str(&format!("{name} = {}\n", toml_string(value)));
    }
    block.push_str(END);
    block.push('\n');
    let next = format!("{}{block}", strip_block(&current));
    fs::write(&path, next).map_err(|error| format!("无法写入 Codex MCP 配置：{error}"))
}

fn write_reverse_config(
    home: &Path,
    launcher: &Path,
    codex_cli: &Path,
    environment: &[(String, String)],
) -> Result<(), String> {
    let path = reverse_config_path(home)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("无法创建 agy MCP 配置目录：{error}"))?;
    }
    let current = fs::read_to_string(&path).unwrap_or_default();
    let mut root = if current.trim().is_empty() {
        json!({})
    } else {
        serde_json::from_str(&current).map_err(|error| format!("无法解析 agy MCP 配置：{error}"))?
    };
    if !root.is_object() {
        root = json!({});
    }
    let servers = root
        .as_object_mut()
        .unwrap()
        .entry("mcpServers")
        .or_insert_with(|| json!({}));
    if !servers.is_object() {
        *servers = json!({});
    }
    let mut env = Map::new();
    env.insert(
        "CODEX_BIN".into(),
        Value::String(codex_cli.to_string_lossy().into_owned()),
    );
    for (name, value) in environment {
        env.insert(name.clone(), Value::String(value.clone()));
    }
    servers.as_object_mut().unwrap().insert(
        CODEX_BRIDGE.into(),
        json!({
            "command": launcher.to_string_lossy(),
            "args": ["mcp-codex"],
            "env": env,
        }),
    );
    write_json(&path, &root)
}

fn write_json(path: &Path, value: &Value) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value)
        .map_err(|error| format!("无法序列化 agy MCP 配置：{error}"))?;
    fs::write(path, format!("{text}\n")).map_err(|error| format!("无法写入 agy MCP 配置：{error}"))
}

fn strip_block(text: &str) -> String {
    strip_marked_block(text, BEGIN, END).unwrap_or_else(|| {
        strip_marked_block(text, LEGACY_BEGIN, LEGACY_END).unwrap_or_else(|| text.to_string())
    })
}

fn strip_marked_block(text: &str, begin: &str, end_marker: &str) -> Option<String> {
    let start = text.find(begin)?;
    let end = text[start..].find(end_marker)?;
    let end = start + end + end_marker.len();
    let mut next = String::new();
    next.push_str(text[..start].trim_end());
    if !next.is_empty() {
        next.push('\n');
    }
    next.push_str(text[end..].trim_start_matches('\n'));
    if !next.ends_with('\n') && !next.is_empty() {
        next.push('\n');
    }
    Some(next)
}

fn config_path(home: &Path) -> Result<PathBuf, String> {
    Ok(home.join(".codex/config.toml"))
}

fn reverse_config_path(home: &Path) -> Result<PathBuf, String> {
    Ok(home.join(".gemini/config/mcp_config.json"))
}

fn toml_string(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inserts_and_removes_marked_block() {
        let original = "model = \"gpt\"\n";
        let stripped = strip_block(&format!(
            "{original}{BEGIN}\n[mcp_servers.agy_bridge]\ncommand = \"x\"\n{END}\n"
        ));
        assert_eq!(stripped, original);
        assert!(!stripped.contains("agy_bridge"));
        let legacy = strip_block(&format!(
            "{original}{LEGACY_BEGIN}\n[mcp_servers.agy_bridge]\ncommand = \"x\"\n{LEGACY_END}\n"
        ));
        assert_eq!(legacy, original);
    }

    #[test]
    fn writes_and_removes_reverse_bridge_without_dropping_other_servers() {
        let home =
            std::env::temp_dir().join(format!("codex-proxy-reverse-mcp-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        fs::create_dir_all(home.join(".gemini/config")).unwrap();
        fs::write(
            home.join(".gemini/config/mcp_config.json"),
            "{\n  \"mcpServers\": {\n    \"sqlite-helper\": { \"command\": \"sqlite\" }\n  }\n}\n",
        )
        .unwrap();
        write_reverse_config(
            &home,
            Path::new("/Applications/代理启动器.app/Contents/MacOS/agent-proxy-launcher"),
            Path::new("/Applications/ChatGPT.app/Contents/Resources/codex-cli/bin/codex"),
            &[("HTTPS_PROXY".into(), "http://127.0.0.1:62987".into())],
        )
        .unwrap();
        let written = fs::read_to_string(home.join(".gemini/config/mcp_config.json")).unwrap();
        assert!(written.contains("codex_bridge"));
        assert!(written.contains("sqlite-helper"));
        assert!(written.contains("mcp-codex"));
        disable_reverse(&home).unwrap();
        let cleaned = fs::read_to_string(home.join(".gemini/config/mcp_config.json")).unwrap();
        assert!(!cleaned.contains("codex_bridge"));
        assert!(cleaned.contains("sqlite-helper"));
        let _ = fs::remove_dir_all(&home);
    }
}
