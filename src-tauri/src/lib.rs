mod agy;
mod codex_cli;
mod collaboration;
mod commands;
mod core;
mod detector;
mod forwarder;
mod launcher;
mod logger;
mod mcp;
mod proxy;
mod store;
mod traffic;
mod types;
#[cfg(target_os = "windows")]
mod windows_dotenv;

pub fn run_mcp_agy() -> Result<(), String> {
    mcp::run_stdio()
}

pub fn run_mcp_codex() -> Result<(), String> {
    mcp::run_stdio_codex()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    commands::run();
}
