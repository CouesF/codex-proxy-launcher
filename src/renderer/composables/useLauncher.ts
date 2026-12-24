import { computed, onMounted, reactive, ref, watch } from 'vue'
import {
  defaultConfig,
  emptyAppInfo,
  type AgyInfo,
  type AgyInstallProgress,
  type CodexAppInfo,
  type CodexCliInfo,
  type CodexStatus,
  type CollaborationStatus,
  type GuiClient,
  type LaunchResult,
  type ProxyTestResult,
  type TrafficVerificationResult,
  type WorkspaceSnapshot,
} from '../../shared/types'
import { codexProxy } from '../api'

export type Operation =
  | 'initial'
  | 'detect'
  | 'choose'
  | 'test'
  | 'copy'
  | 'launch'
  | 'direct'
  | 'verify'
  | 'stop'
  | 'logs'
  | 'agy'
  | 'install'
  | 'codexcli'
  | 'collab'

const emptyCollaboration = (): CollaborationStatus => ({
  available: false,
  enabled: false,
  codexToAgy: false,
  agyToCodex: false,
  codexInstalled: false,
  codexCliFound: false,
  agyInstalled: false,
  agyLoggedIn: false,
  proxyReady: false,
  mcpConfigured: false,
  forwardMcpConfigured: false,
  reverseMcpConfigured: false,
  message: '正在检测本机客户端。',
})

const emptyStatus = (): CodexStatus => ({
  isRunning: false,
  pidList: [],
  launchStatus: 'not_started',
  message: '尚未启动。',
})

export function useLauncher() {
  const config = reactive({ ...defaultConfig })
  const codexInfo = ref<CodexAppInfo>({ ...emptyAppInfo })
  const antigravityInfo = ref<CodexAppInfo>({ ...emptyAppInfo })
  const devinInfo = ref<CodexAppInfo>({ ...emptyAppInfo })
  const agyInfo = ref<AgyInfo>({ installed: false, loggedIn: false })
  const codexCliInfo = ref<CodexCliInfo>({
    installed: false,
    loggedIn: false,
    bundled: false,
  })
  const collaboration = ref<CollaborationStatus>(emptyCollaboration())
  const statuses = reactive<Record<GuiClient, CodexStatus>>({
    codex: emptyStatus(),
    antigravity: emptyStatus(),
    devin: emptyStatus(),
  })
  const launchResults = reactive<Partial<Record<GuiClient, LaunchResult>>>({})
  const trafficResults = reactive<
    Partial<Record<GuiClient, TrafficVerificationResult>>
  >({})
  const proxyTest = ref<ProxyTestResult>()
  const installProgress = ref<AgyInstallProgress>()
  const loginUrl = ref('')
  const loginCode = ref('')
  const operation = ref<Operation>()
  const notice = ref('')
  const noticeTone = ref<'info' | 'error'>('info')
  const whitelistInput = ref('')
  const initialized = ref(false)
  let progressTimer: ReturnType<typeof setInterval> | undefined
  let saveTimer: ReturnType<typeof setTimeout> | undefined

  const busy = computed(() => Boolean(operation.value))
  const isAuthProxy = computed(() => config.protocol === 'httpsauth')
  const proxyAddress = computed(() =>
    isAuthProxy.value
      ? 'http://127.0.0.1:<本机转发端口>'
      : `${config.protocol}://${config.host || '—'}:${
          Number.isFinite(config.port) ? config.port : '—'
        }`,
  )
  const backendProxyAddress = computed(() =>
    config.protocol === 'socks5'
      ? proxyAddress.value.replace(/^socks5:/u, 'socks5h:')
      : proxyAddress.value,
  )
  const configValid = computed(
    () =>
      config.host.trim().length > 0 &&
      Number.isInteger(config.port) &&
      config.port >= 1 &&
      config.port <= 65_535 &&
      (!isAuthProxy.value ||
        (config.username.length > 0 &&
          !config.username.includes(':') &&
          config.password.length > 0)),
  )
  const platformLabel = computed(() =>
    (codexInfo.value.platform ?? antigravityInfo.value.platform) === 'windows'
      ? 'Windows'
      : 'macOS',
  )
  const showCollaboration = computed(
    () =>
      collaboration.value.agyInstalled &&
      (collaboration.value.codexInstalled || collaboration.value.codexCliFound),
  )
  const proxyReady = computed(() => config.enabled && configValid.value)

  watch(
    config,
    () => {
      if (!initialized.value) return
      if (saveTimer) clearTimeout(saveTimer)
      saveTimer = setTimeout(() => {
        codexProxy
          .saveConfig({ ...config })
          .then((savedConfig) => {
            if (savedConfig.bypassList !== config.bypassList) {
              config.bypassList = savedConfig.bypassList
            }
            if (savedConfig.whitelist.join('\0') !== config.whitelist.join('\0')) {
              config.whitelist = [...savedConfig.whitelist]
            }
          })
          .catch((error: unknown) => {
            setNotice(readableError(error), 'error')
          })
      }, 350)
    },
    { deep: true },
  )

  onMounted(async () => {
    operation.value = 'initial'
    try {
      const [storedConfig, workspace] = await Promise.all([
        codexProxy.getConfig(),
        codexProxy.detectWorkspace(),
      ])
      Object.assign(config, storedConfig)
      applyWorkspace(workspace)
      await refreshStatuses()
    } catch (error) {
      setNotice(readableError(error), 'error')
    } finally {
      initialized.value = true
      operation.value = undefined
    }
  })

  function applyWorkspace(workspace: WorkspaceSnapshot): void {
    codexInfo.value = workspace.codex
    antigravityInfo.value = workspace.antigravity
    devinInfo.value = workspace.devin
    agyInfo.value = workspace.agy
    codexCliInfo.value = workspace.codexCli
    collaboration.value = workspace.collaboration
  }

  async function refreshWorkspace(): Promise<void> {
    applyWorkspace(await codexProxy.detectWorkspace())
    await refreshStatuses()
  }

  async function refreshStatuses(): Promise<void> {
    const [codex, antigravity, devin] = await Promise.all([
      codexProxy.getClientStatus('codex'),
      codexProxy.getClientStatus('antigravity'),
      codexProxy.getClientStatus('devin'),
    ])
    statuses.codex = codex
    statuses.antigravity = antigravity
    statuses.devin = devin
  }

  function infoOf(client: GuiClient): CodexAppInfo {
    return { codex: codexInfo, antigravity: antigravityInfo, devin: devinInfo }[client].value
  }

  function canLaunch(client: GuiClient): boolean {
    const info = infoOf(client)
    return info.installed && Boolean(info.executablePath)
  }

  async function detectAll(): Promise<void> {
    await run('detect', async () => {
      await refreshWorkspace()
      setNotice('已完成本机客户端检测。')
    })
  }

  async function chooseClient(client: GuiClient): Promise<void> {
    await run('choose', async () => {
      const choose = {
        codex: codexProxy.chooseCodex,
        antigravity: codexProxy.chooseAntigravity,
        devin: codexProxy.chooseDevin,
      }[client]
      const info = await choose()
      await refreshWorkspace()
      setNotice(
        info.executablePath
          ? `已选择 ${clientLabel(client)}。`
          : (info.warning ?? ''),
      )
    })
  }

  async function openDevinDownload(): Promise<void> {
    try {
      await codexProxy.openDevinDownload()
    } catch (error) {
      setNotice(readableError(error), 'error')
    }
  }

  async function testProxy(): Promise<void> {
    await run('test', async () => {
      proxyTest.value = await codexProxy.testProxy({ ...config })
    })
  }

  async function launchClient(client: GuiClient): Promise<void> {
    await run('launch', async () => {
      launchResults[client] = await codexProxy.launchClient({ ...config }, client)
      await refreshWorkspace()
      setNotice(
        launchResults[client]?.message ?? '',
        launchResults[client]?.success ? 'info' : 'error',
      )
    })
  }

  async function launchDirectly(client: GuiClient): Promise<void> {
    await run('direct', async () => {
      launchResults[client] = await codexProxy.launchClientDirectly(client)
      await refreshWorkspace()
      setNotice(
        launchResults[client]?.message ?? '',
        launchResults[client]?.success ? 'info' : 'error',
      )
    })
  }

  async function copyLaunchScript(client: GuiClient): Promise<void> {
    await run('copy', async () => {
      const result = await codexProxy.copyLaunchScript({ ...config }, client)
      setNotice(result.message, result.success ? 'info' : 'error')
    })
  }

  async function verifyTraffic(client: GuiClient): Promise<void> {
    await run('verify', async () => {
      trafficResults[client] = await codexProxy.verifyProxyTraffic(
        { ...config },
        client,
      )
      if (launchResults[client] && trafficResults[client]?.verified) {
        launchResults[client] = {
          ...launchResults[client]!,
          status: 'proxy_verified',
          trafficVerified: true,
        }
      }
      await refreshStatuses()
      setNotice(
        trafficResults[client]?.message ?? '',
        trafficResults[client]?.verified ? 'info' : 'error',
      )
    })
  }

  async function stopClient(client: GuiClient): Promise<void> {
    await run('stop', async () => {
      const result = await codexProxy.stopClient(client)
      await refreshWorkspace()
      setNotice(result.message, result.success ? 'info' : 'error')
    })
  }

  async function installAgy(): Promise<void> {
    startInstallProgressPolling()
    await run('install', async () => {
      const result = await codexProxy.installAgy({ ...config })
      await refreshWorkspace()
      setNotice(result.message, result.success ? 'info' : 'error')
      if (result.success && agyInfo.value.installed && !agyInfo.value.loggedIn) {
        await beginAgyLogin()
      }
    })
    stopInstallProgressPolling()
    installProgress.value = await codexProxy.getAgyInstallProgress()
  }

  function startInstallProgressPolling(): void {
    stopInstallProgressPolling()
    const poll = () => {
      codexProxy
        .getAgyInstallProgress()
        .then((progress) => {
          installProgress.value = progress
        })
        .catch(() => undefined)
    }
    poll()
    progressTimer = setInterval(poll, 500)
  }

  function stopInstallProgressPolling(): void {
    if (progressTimer) {
      clearInterval(progressTimer)
      progressTimer = undefined
    }
  }

  async function loginAgy(): Promise<void> {
    await run('agy', beginAgyLogin)
  }

  async function beginAgyLogin(): Promise<void> {
    const result = await codexProxy.loginAgy({ ...config })
    loginUrl.value = result.url ?? ''
    setNotice(result.message, result.success ? 'info' : 'error')
  }

  async function copyLoginUrl(): Promise<void> {
    if (!loginUrl.value) return
    await run('agy', async () => {
      const result = await codexProxy.copyAgyLoginUrl(loginUrl.value)
      setNotice(result.message, result.success ? 'info' : 'error')
    })
  }

  async function submitLoginCode(): Promise<void> {
    await run('agy', async () => {
      const result = await codexProxy.submitAgyLoginCode(loginCode.value, {
        ...config,
      })
      await refreshWorkspace()
      if (result.success) {
        loginUrl.value = ''
        loginCode.value = ''
      }
      setNotice(result.message, result.success ? 'info' : 'error')
    })
  }

  async function launchAgy(): Promise<void> {
    await run('agy', async () => {
      const result = await codexProxy.launchAgy({ ...config })
      await refreshWorkspace()
      setNotice(result.message, result.success ? 'info' : 'error')
    })
  }

  async function installCodexCli(): Promise<void> {
    await run('codexcli', async () => {
      const result = await codexProxy.installCodexCli({ ...config })
      await refreshWorkspace()
      setNotice(result.message, result.success ? 'info' : 'error')
    })
  }

  async function launchCodexCli(): Promise<void> {
    await run('codexcli', async () => {
      const result = await codexProxy.launchCodexCli({ ...config })
      await refreshWorkspace()
      setNotice(result.message, result.success ? 'info' : 'error')
    })
  }

  async function loginCodexCli(): Promise<void> {
    await run('codexcli', async () => {
      const result = await codexProxy.loginCodexCli({ ...config })
      setNotice(result.message, result.success ? 'info' : 'error')
    })
  }

  async function refreshCodexCli(): Promise<void> {
    await run('codexcli', async () => {
      codexCliInfo.value = await codexProxy.refreshCodexCli()
      await refreshWorkspace()
      setNotice(
        codexCliInfo.value.loggedIn ? 'Codex CLI 已登录。' : 'Codex CLI 尚未登录。',
      )
    })
  }

  async function refreshAgy(): Promise<void> {
    await run('agy', async () => {
      agyInfo.value = await codexProxy.refreshAgy({ ...config })
      await refreshWorkspace()
      setNotice(agyInfo.value.loggedIn ? 'agy 已登录。' : 'agy 尚未登录。')
    })
  }

  async function setCollaboration(
    codexToAgy: boolean,
    agyToCodex: boolean,
  ): Promise<void> {
    await run('collab', async () => {
      collaboration.value = await codexProxy.setCollaboration(
        codexToAgy,
        agyToCodex,
        { ...config },
      )
      setNotice(collaboration.value.message)
    })
  }

  async function openLogs(): Promise<void> {
    await run('logs', async () => {
      const result = await codexProxy.openLogs()
      setNotice(result.message, result.success ? 'info' : 'error')
    })
  }

  function addWhitelistEntries(): void {
    const entries = whitelistInput.value
      .split(/[;,\n]/u)
      .map((entry) => entry.trim())
      .filter(Boolean)
    for (const entry of entries) {
      if (
        !config.whitelist.some(
          (existing) => existing.toLowerCase() === entry.toLowerCase(),
        )
      ) {
        config.whitelist.push(entry)
      }
    }
    whitelistInput.value = ''
  }

  function removeWhitelistEntry(index: number): void {
    config.whitelist.splice(index, 1)
  }

  async function run(
    name: Operation,
    action: () => Promise<void>,
  ): Promise<void> {
    operation.value = name
    notice.value = ''
    try {
      await action()
    } catch (error) {
      setNotice(readableError(error), 'error')
    } finally {
      operation.value = undefined
    }
  }

  function setNotice(message: string, tone: 'info' | 'error' = 'info'): void {
    notice.value = message
    noticeTone.value = tone
  }

  return {
    config,
    agyInfo,
    codexCliInfo,
    collaboration,
    statuses,
    launchResults,
    trafficResults,
    proxyTest,
    installProgress,
    loginUrl,
    loginCode,
    operation,
    notice,
    noticeTone,
    whitelistInput,
    busy,
    isAuthProxy,
    proxyAddress,
    backendProxyAddress,
    configValid,
    platformLabel,
    showCollaboration,
    proxyReady,
    infoOf,
    canLaunch,
    detectAll,
    chooseClient,
    openDevinDownload,
    testProxy,
    launchClient,
    launchDirectly,
    copyLaunchScript,
    verifyTraffic,
    stopClient,
    installAgy,
    loginAgy,
    copyLoginUrl,
    submitLoginCode,
    launchAgy,
    refreshAgy,
    installCodexCli,
    launchCodexCli,
    loginCodexCli,
    refreshCodexCli,
    setCollaboration,
    openLogs,
    addWhitelistEntries,
    removeWhitelistEntry,
  }
}

export function clientLabel(client: GuiClient): string {
  return { codex: 'Codex', antigravity: 'Antigravity', devin: 'Devin' }[client]
}

export function runtimeLabel(info: CodexAppInfo): string {
  if (info.runtimeType === 'electron') return 'Electron'
  if (info.runtimeType === 'codex_chromium') return 'Codex Chromium'
  return '未识别'
}

function readableError(error: unknown): string {
  if (error instanceof Error) return error.message
  if (typeof error === 'string' && error.trim()) return error
  return '操作失败，请打开日志目录查看详情。'
}
