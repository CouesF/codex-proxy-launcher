import { invoke } from '@tauri-apps/api/core'
import type {
  ActionResult,
  AgyInfo,
  AgyInstallProgress,
  AgyLoginStart,
  CodexAppInfo,
  CodexCliInfo,
  CodexProxyApi,
  CodexProxyConfig,
  CodexStatus,
  CollaborationStatus,
  GuiClient,
  LaunchResult,
  ProxyTestResult,
  TrafficVerificationResult,
  WorkspaceSnapshot,
} from '../shared/types'

function inTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window
}

async function call<T>(
  command: string,
  args?: Record<string, unknown>,
): Promise<T> {
  if (!inTauri()) {
    return previewCall<T>(command, args)
  }
  return invoke<T>(command, args)
}

async function previewCall<T>(
  command: string,
  args?: Record<string, unknown>,
): Promise<T> {
  const { previewInvoke } = await import('./preview')
  return previewInvoke<T>(command, args)
}

export const codexProxy: CodexProxyApi = Object.freeze({
  getConfig: () => call<CodexProxyConfig>('get_config'),
  saveConfig: (config: CodexProxyConfig) =>
    call<CodexProxyConfig>('save_config', { config }),
  detectWorkspace: () => call<WorkspaceSnapshot>('detect_workspace'),
  chooseCodex: () => call<CodexAppInfo>('choose_codex'),
  chooseAntigravity: () => call<CodexAppInfo>('choose_antigravity'),
  chooseDevin: () => call<CodexAppInfo>('choose_devin'),
  openDevinDownload: () => {
    if (inTauri()) return call<void>('open_devin_download')
    window.open('https://devin.ai/download', '_blank', 'noopener,noreferrer')
    return Promise.resolve()
  },
  testProxy: (config: CodexProxyConfig) =>
    call<ProxyTestResult>('test_proxy', { config }),
  copyLaunchScript: (config: CodexProxyConfig, client: GuiClient) =>
    call<ActionResult>('copy_launch_script', { config, client }),
  launchClient: (config: CodexProxyConfig, client: GuiClient) =>
    call<LaunchResult>('launch_client', { config, client }),
  launchClientDirectly: (client: GuiClient) =>
    call<LaunchResult>('launch_client_directly', { client }),
  verifyProxyTraffic: (config: CodexProxyConfig, client: GuiClient) =>
    call<TrafficVerificationResult>('verify_proxy_traffic', { config, client }),
  stopClient: (client: GuiClient) =>
    call<ActionResult>('stop_client', { client }),
  getClientStatus: (client: GuiClient) =>
    call<CodexStatus>('get_client_status', { client }),
  getAgyInstallProgress: () =>
    call<AgyInstallProgress>('get_agy_install_progress'),
  installAgy: (config: CodexProxyConfig) =>
    call<ActionResult>('install_agy', { config }),
  loginAgy: (config: CodexProxyConfig) =>
    call<AgyLoginStart>('login_agy', { config }),
  submitAgyLoginCode: (code: string, config: CodexProxyConfig) =>
    call<ActionResult>('submit_agy_login_code', { code, config }),
  copyAgyLoginUrl: (url: string) =>
    call<ActionResult>('copy_agy_login_url', { url }),
  launchAgy: (config: CodexProxyConfig) =>
    call<ActionResult>('launch_agy', { config }),
  refreshAgy: (config: CodexProxyConfig) =>
    call<AgyInfo>('refresh_agy', { config }),
  installCodexCli: (config: CodexProxyConfig) =>
    call<ActionResult>('install_codex_cli', { config }),
  launchCodexCli: (config: CodexProxyConfig) =>
    call<ActionResult>('launch_codex_cli', { config }),
  loginCodexCli: (config: CodexProxyConfig) =>
    call<ActionResult>('login_codex_cli', { config }),
  refreshCodexCli: () => call<CodexCliInfo>('refresh_codex_cli'),
  setCollaboration: (
    codexToAgy: boolean,
    agyToCodex: boolean,
    config: CodexProxyConfig,
  ) =>
    call<CollaborationStatus>('set_collaboration', {
      codexToAgy,
      agyToCodex,
      config,
    }),
  openLogs: () => call<ActionResult>('open_logs'),
})
