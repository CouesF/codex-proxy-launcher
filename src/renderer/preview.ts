import {
  defaultConfig,
  type ActionResult,
  type AgyInfo,
  type CodexAppInfo,
  type CodexProxyConfig,
  type CodexStatus,
  type CollaborationStatus,
  type GuiClient,
  type LaunchResult,
  type ProxyTestResult,
  type TrafficVerificationResult,
  type WorkspaceSnapshot,
} from '../shared/types'

let config: CodexProxyConfig = {
  ...defaultConfig,
  protocol: 'httpsauth',
  host: 'proxy.example.sslip.io',
  port: 443,
  username: 'demo',
  password: 'demo',
}

let collaboration: CollaborationStatus = {
  available: true,
  enabled: true,
  codexToAgy: true,
  agyToCodex: true,
  codexInstalled: true,
  codexCliFound: true,
  agyInstalled: true,
  agyLoggedIn: true,
  proxyReady: true,
  mcpConfigured: true,
  forwardMcpConfigured: true,
  reverseMcpConfigured: true,
  message: '双向协作已接通。请用本启动器重新启动 Codex 和 agy。',
}

const desktop = (
  name: string,
  running: boolean,
): CodexAppInfo => ({
  platform: 'macos',
  installed: true,
  appPath: `/Applications/${name}.app`,
  executablePath: `/Applications/${name}.app/Contents/MacOS/${name}`,
  version: '1.0.0',
  isElectron: true,
  runtimeType: 'electron',
  proxySwitchCompatible: true,
  isRunning: running,
  pidList: running ? [12001] : [],
})

let devin: CodexAppInfo = {
  ...desktop('Devin Desktop', false),
  installed: false,
  appPath: undefined,
  executablePath: undefined,
  version: undefined,
  isElectron: false,
  runtimeType: 'unknown',
  proxySwitchCompatible: false,
  warning: '没有找到 Devin Desktop。可下载安装，或手动选择已有应用。',
}

function workspace(): WorkspaceSnapshot {
  return {
    codex: desktop('ChatGPT', true),
    antigravity: {
      platform: 'macos',
      installed: false,
      isElectron: false,
      runtimeType: 'unknown',
      proxySwitchCompatible: false,
      isRunning: false,
      pidList: [],
      warning: '没有找到 Antigravity.app。',
    },
    devin,
    agy: {
      installed: true,
      path: '/Users/demo/.local/bin/agy',
      version: '1.6.2',
      loggedIn: true,
    } satisfies AgyInfo,
    codexCli: {
      installed: true,
      path: '/Applications/ChatGPT.app/Contents/Resources/codex-cli/bin/codex',
      version: 'codex-cli 0.180.0-alpha.5',
      loggedIn: true,
      bundled: true,
    },
    collaboration,
  }
}

function status(running: boolean): CodexStatus {
  return {
    isRunning: running,
    pidList: running ? [12001] : [],
    launchStatus: running ? 'proxy_unverified' : 'not_started',
    message: running ? '已带代理参数启动，尚未验证实际流量。' : '尚未启动。',
  }
}

export async function previewInvoke<T>(
  command: string,
  args?: Record<string, unknown>,
): Promise<T> {
  switch (command) {
    case 'get_config':
      return config as T
    case 'save_config':
      config = { ...(args?.config as CodexProxyConfig) }
      return config as T
    case 'detect_workspace':
      return workspace() as T
    case 'get_client_status':
      return status(args?.client === 'codex') as T
    case 'test_proxy':
      return {
        success: true,
        latency: 180,
        message: '代理端口、HTTP 握手和 HTTPS 请求均成功。',
        proxyAddress: 'http://127.0.0.1:49330',
        stage: 'https',
      } satisfies ProxyTestResult as T
    case 'launch_client':
    case 'launch_client_directly':
      return {
        success: true,
        status: 'proxy_unverified',
        message: '已启动。',
        proxyArgsPassed: command === 'launch_client',
        trafficVerified: false,
      } satisfies LaunchResult as T
    case 'verify_proxy_traffic':
      return {
        verified: true,
        message: '已找到代理流量证据。',
        evidence: ['preview'],
        netLogPath: '',
      } satisfies TrafficVerificationResult as T
    case 'set_collaboration':
      collaboration = {
        ...collaboration,
        codexToAgy: Boolean(args?.codexToAgy),
        agyToCodex: Boolean(args?.agyToCodex),
        enabled: Boolean(args?.codexToAgy) || Boolean(args?.agyToCodex),
        message: '协作设置已更新。',
      }
      return collaboration as T
    case 'refresh_agy':
      return workspace().agy as T
    case 'refresh_codex_cli':
      return workspace().codexCli as T
    case 'get_agy_install_progress':
      return {
        active: false,
        stage: 'idle',
        detail: '当前没有进行中的 agy 安装。',
        downloadedBytes: 0,
      } as T
    case 'choose_codex':
    case 'choose_antigravity':
      return workspace()[
        command === 'choose_codex' ? 'codex' : 'antigravity'
      ] as T
    case 'choose_devin':
      devin = desktop('Devin Desktop', false)
      return devin as T
    default:
      return {
        success: true,
        message: `预览环境已执行 ${command}。`,
      } satisfies ActionResult as T
  }
}

export type { GuiClient }
