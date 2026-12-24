export type ProxyProtocol = 'socks5' | 'http' | 'httpsauth'
export type GuiClient = 'codex' | 'antigravity' | 'devin'

export interface CodexProxyConfig {
  enabled: boolean
  protocol: ProxyProtocol
  host: string
  port: number
  username: string
  password: string
  bypassList: string
  whitelist: string[]
  closeExistingInstance: boolean
  enableDebugLog: boolean
}

export type CodexRuntimeType = 'electron' | 'codex_chromium' | 'unknown'
export type AppPlatform = 'macos' | 'windows'

export interface CodexAppInfo {
  platform?: AppPlatform
  installed: boolean
  appPath?: string
  executablePath?: string
  bundleId?: string
  version?: string
  isElectron: boolean
  runtimeType: CodexRuntimeType
  proxySwitchCompatible: boolean
  isRunning: boolean
  pidList: number[]
  warning?: string
}

export interface CodexCliInfo {
  installed: boolean
  path?: string
  version?: string
  loggedIn: boolean
  bundled: boolean
  warning?: string
}

export interface AgyInfo {
  installed: boolean
  path?: string
  version?: string
  loggedIn: boolean
  warning?: string
}

export interface AgyInstallProgress {
  active: boolean
  stage: string
  detail: string
  downloadedBytes: number
  totalBytes?: number
  percent?: number
}

export interface AgyLoginStart {
  success: boolean
  message: string
  url?: string
}

export interface CollaborationStatus {
  available: boolean
  enabled: boolean
  codexToAgy: boolean
  agyToCodex: boolean
  codexInstalled: boolean
  codexCliFound: boolean
  agyInstalled: boolean
  agyLoggedIn: boolean
  proxyReady: boolean
  mcpConfigured: boolean
  forwardMcpConfigured: boolean
  reverseMcpConfigured: boolean
  message: string
}

export interface WorkspaceSnapshot {
  codex: CodexAppInfo
  codexCli: CodexCliInfo
  antigravity: CodexAppInfo
  devin: CodexAppInfo
  agy: AgyInfo
  collaboration: CollaborationStatus
}

export type ProxyTestStage = 'validation' | 'tcp' | 'handshake' | 'https'

export interface ProxyTestResult {
  success: boolean
  latency?: number
  message: string
  proxyAddress: string
  stage: ProxyTestStage
}

export type ProxyLaunchStatus =
  | 'not_started'
  | 'app_not_found'
  | 'proxy_unreachable'
  | 'launch_failed'
  | 'launched_with_proxy_args'
  | 'proxy_unverified'
  | 'proxy_verified'

export interface LaunchResult {
  success: boolean
  status: ProxyLaunchStatus
  pid?: number
  message: string
  executablePath?: string
  args?: string[]
  proxyArgsPassed: boolean
  trafficVerified: boolean
}

export interface ActionResult {
  success: boolean
  message: string
}

export interface CodexStatus {
  isRunning: boolean
  pidList: number[]
  launchStatus: ProxyLaunchStatus
  message: string
}

export interface TrafficVerificationResult {
  verified: boolean
  message: string
  evidence: string[]
  netLogPath: string
}

export interface CodexProxyApi {
  getConfig(): Promise<CodexProxyConfig>
  saveConfig(config: CodexProxyConfig): Promise<CodexProxyConfig>
  detectWorkspace(): Promise<WorkspaceSnapshot>
  chooseCodex(): Promise<CodexAppInfo>
  chooseAntigravity(): Promise<CodexAppInfo>
  chooseDevin(): Promise<CodexAppInfo>
  openDevinDownload(): Promise<void>
  testProxy(config: CodexProxyConfig): Promise<ProxyTestResult>
  copyLaunchScript(config: CodexProxyConfig, client: GuiClient): Promise<ActionResult>
  launchClient(config: CodexProxyConfig, client: GuiClient): Promise<LaunchResult>
  launchClientDirectly(client: GuiClient): Promise<LaunchResult>
  verifyProxyTraffic(
    config: CodexProxyConfig,
    client: GuiClient,
  ): Promise<TrafficVerificationResult>
  stopClient(client: GuiClient): Promise<ActionResult>
  getClientStatus(client: GuiClient): Promise<CodexStatus>
  getAgyInstallProgress(): Promise<AgyInstallProgress>
  installAgy(config: CodexProxyConfig): Promise<ActionResult>
  loginAgy(config: CodexProxyConfig): Promise<AgyLoginStart>
  submitAgyLoginCode(
    code: string,
    config: CodexProxyConfig,
  ): Promise<ActionResult>
  copyAgyLoginUrl(url: string): Promise<ActionResult>
  launchAgy(config: CodexProxyConfig): Promise<ActionResult>
  refreshAgy(config: CodexProxyConfig): Promise<AgyInfo>
  installCodexCli(config: CodexProxyConfig): Promise<ActionResult>
  launchCodexCli(config: CodexProxyConfig): Promise<ActionResult>
  loginCodexCli(config: CodexProxyConfig): Promise<ActionResult>
  refreshCodexCli(): Promise<CodexCliInfo>
  setCollaboration(
    codexToAgy: boolean,
    agyToCodex: boolean,
    config: CodexProxyConfig,
  ): Promise<CollaborationStatus>
  openLogs(): Promise<ActionResult>
}

export const defaultConfig: Readonly<CodexProxyConfig> = Object.freeze({
  enabled: true,
  protocol: 'socks5',
  host: '127.0.0.1',
  port: 7890,
  username: '',
  password: '',
  bypassList:
    'localhost;127.0.0.1;[::1];<local>;10.0.0.0/8;172.16.0.0/12;192.168.0.0/16;169.254.0.0/16;fc00::/7;fe80::/10',
  whitelist: [],
  closeExistingInstance: true,
  enableDebugLog: true,
})

export const emptyAppInfo: CodexAppInfo = {
  installed: false,
  isElectron: false,
  runtimeType: 'unknown',
  proxySwitchCompatible: false,
  isRunning: false,
  pidList: [],
}
