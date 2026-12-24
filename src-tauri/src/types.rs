use serde::{Deserialize, Serialize};

use crate::core::DEFAULT_BYPASS_LIST;

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CodexProxyConfig {
    pub enabled: bool,
    pub protocol: ProxyProtocol,
    pub host: String,
    pub port: u16,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub password: String,
    pub bypass_list: String,
    #[serde(default)]
    pub whitelist: Vec<String>,
    pub close_existing_instance: bool,
    pub enable_debug_log: bool,
}

impl std::fmt::Debug for CodexProxyConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CodexProxyConfig")
            .field("enabled", &self.enabled)
            .field("protocol", &self.protocol)
            .field("host", &self.host)
            .field("port", &self.port)
            .field("username", &self.username)
            .field("password", &"[REDACTED]")
            .finish_non_exhaustive()
    }
}

impl Default for CodexProxyConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            protocol: ProxyProtocol::Socks5,
            host: "127.0.0.1".into(),
            port: 7890,
            username: String::new(),
            password: String::new(),
            bypass_list: DEFAULT_BYPASS_LIST.into(),
            whitelist: Vec::new(),
            close_existing_instance: true,
            enable_debug_log: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ProxyProtocol {
    Socks5,
    Http,
    /// HTTP proxy reached over TLS with Basic credentials. Chromium cannot
    /// carry credentials, so a loopback forwarder terminates this hop.
    HttpsAuth,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CodexRuntimeType {
    Electron,
    CodexChromium,
    Unknown,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AppPlatform {
    #[cfg(target_os = "macos")]
    Macos,
    #[cfg(target_os = "windows")]
    Windows,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum GuiClient {
    Codex,
    Antigravity,
    Devin,
}

impl GuiClient {
    pub fn label(self) -> &'static str {
        match self {
            Self::Codex => "Codex",
            Self::Antigravity => "Antigravity",
            Self::Devin => "Devin",
        }
    }

    pub fn net_log_name(self) -> &'static str {
        match self {
            Self::Codex => "codex-net-log.json",
            Self::Antigravity => "antigravity-net-log.json",
            Self::Devin => "devin-net-log.json",
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CodexAppInfo {
    pub platform: AppPlatform,
    pub installed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub app_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub executable_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bundle_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    pub is_electron: bool,
    pub runtime_type: CodexRuntimeType,
    pub proxy_switch_compatible: bool,
    pub is_running: bool,
    pub pid_list: Vec<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warning: Option<String>,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProxyTestStage {
    Validation,
    Tcp,
    Handshake,
    Https,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxyTestResult {
    pub success: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latency: Option<u128>,
    pub message: String,
    pub proxy_address: String,
    pub stage: ProxyTestStage,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ProxyLaunchStatus {
    NotStarted,
    AppNotFound,
    ProxyUnreachable,
    LaunchFailed,
    LaunchedWithProxyArgs,
    ProxyUnverified,
    ProxyVerified,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchResult {
    pub success: bool,
    pub status: ProxyLaunchStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pid: Option<u32>,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub executable_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub args: Option<Vec<String>>,
    pub proxy_args_passed: bool,
    pub traffic_verified: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionResult {
    pub success: bool,
    pub message: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CodexStatus {
    pub is_running: bool,
    pub pid_list: Vec<u32>,
    pub launch_status: ProxyLaunchStatus,
    pub message: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrafficVerificationResult {
    pub verified: bool,
    pub message: String,
    pub evidence: Vec<String>,
    pub net_log_path: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CodexCliInfo {
    pub installed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    pub logged_in: bool,
    pub bundled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warning: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgyInfo {
    pub installed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    pub logged_in: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warning: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgyInstallProgress {
    pub active: bool,
    pub stage: String,
    pub detail: String,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub percent: Option<u8>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgyLoginStart {
    pub success: bool,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CollaborationDirection {
    #[default]
    Off,
    CodexToAgy,
    AgyToCodex,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CollaborationFlags {
    #[serde(default)]
    pub codex_to_agy: bool,
    #[serde(default)]
    pub agy_to_codex: bool,
}

impl CollaborationFlags {
    pub fn enabled(self) -> bool {
        self.codex_to_agy || self.agy_to_codex
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CollaborationStatus {
    pub available: bool,
    pub enabled: bool,
    pub codex_to_agy: bool,
    pub agy_to_codex: bool,
    pub codex_installed: bool,
    pub codex_cli_found: bool,
    pub agy_installed: bool,
    pub agy_logged_in: bool,
    pub proxy_ready: bool,
    pub mcp_configured: bool,
    pub forward_mcp_configured: bool,
    pub reverse_mcp_configured: bool,
    pub message: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceSnapshot {
    pub codex: CodexAppInfo,
    pub codex_cli: CodexCliInfo,
    pub antigravity: CodexAppInfo,
    pub devin: CodexAppInfo,
    pub agy: AgyInfo,
    pub collaboration: CollaborationStatus,
}
