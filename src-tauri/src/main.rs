#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("mcp-agy") => {
            if let Err(error) = codex_proxy_launcher_lib::run_mcp_agy() {
                eprintln!("{error}");
                std::process::exit(1);
            }
            return;
        }
        Some("mcp-codex") => {
            if let Err(error) = codex_proxy_launcher_lib::run_mcp_codex() {
                eprintln!("{error}");
                std::process::exit(1);
            }
            return;
        }
        _ => {}
    }
    codex_proxy_launcher_lib::run();
}
