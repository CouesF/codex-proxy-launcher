<script setup lang="ts">
import { isTauri } from '@tauri-apps/api/core'
import { computed, ref } from 'vue'
import CliCard from './components/CliCard.vue'
import CollaborationCard from './components/CollaborationCard.vue'
import LauncherPanel from './components/LauncherPanel.vue'
import ProductColumn from './components/ProductColumn.vue'
import ProxyCard from './components/ProxyCard.vue'
import { useLauncher } from './composables/useLauncher'

const {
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
} = useLauncher()

const clientOptions = [
  { id: 'codex-desktop', label: 'Codex 桌面端' },
  { id: 'codex-cli', label: 'Codex CLI' },
  { id: 'antigravity-desktop', label: 'Antigravity 桌面端' },
  { id: 'agy-cli', label: 'agy CLI' },
  { id: 'devin-desktop', label: 'Devin 桌面端' },
] as const
type ClientId = (typeof clientOptions)[number]['id']
const selectionKey = 'agent-proxy-launcher.visible-clients'

function readClientSelection(): ClientId[] {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(selectionKey) ?? '[]')
    return Array.isArray(saved)
      ? clientOptions.map(({ id }) => id).filter((id) => saved.includes(id))
      : []
  } catch {
    return []
  }
}

const visibleClients = ref(readClientSelection())
const choosingClients = ref(visibleClients.value.length === 0)
const launchersOpen = ref(true)
const selectionError = ref('')
const shows = (id: ClientId) => visibleClients.value.includes(id)
const showCodex = computed(() => shows('codex-desktop') || shows('codex-cli'))
const showAntigravity = computed(() => shows('antigravity-desktop') || shows('agy-cli'))
const showDevin = computed(() => shows('devin-desktop'))
const productGrid = computed(() => {
  const count = [showCodex, showAntigravity, showDevin].filter((group) => group.value).length
  return ['product-grid', count < 2 ? 'single-product' : count === 3 ? 'three-products' : '']
})

function toggleClientPicker(): void {
  choosingClients.value = !launchersOpen.value || !choosingClients.value
  launchersOpen.value = true
}

function updateClientSelection(id: ClientId, event: Event): void {
  const input = event.target as HTMLInputElement
  const next = input.checked
    ? [...visibleClients.value, id]
    : visibleClients.value.filter((client) => client !== id)
  try {
    localStorage.setItem(selectionKey, JSON.stringify(next))
    visibleClients.value = next
    selectionError.value = ''
  } catch {
    input.checked = shows(id)
    selectionError.value = '无法保存客户端选择，请重试。'
  }
}
</script>

<template>
  <div
    v-if="isTauri()"
    class="titlebar"
    aria-hidden="true"
    data-tauri-drag-region
  >
    <span data-tauri-drag-region>代理启动器</span>
  </div>
  <main :class="['shell', { 'desktop-shell': isTauri() }]">
    <header class="hero">
      <div>
        <p class="eyebrow">{{ platformLabel }} · 本机客户端</p>
        <h1>代理启动器</h1>
      </div>
    </header>

    <div
      v-if="notice"
      :class="['notice', noticeTone]"
      role="status"
    >
      {{ notice }}
    </div>

    <ProxyCard
      :config="config"
      :busy="busy"
      :testing="operation === 'test'"
      :detecting="operation === 'detect'"
      :is-auth-proxy="isAuthProxy"
      :config-valid="configValid"
      :proxy-address="proxyAddress"
      :backend-proxy-address="backendProxyAddress"
      :whitelist-input="whitelistInput"
      :test-message="proxyTest?.message"
      :test-passed="proxyTest?.success"
      @update:whitelist-input="whitelistInput = $event"
      @test="testProxy"
      @detect="detectAll"
      @logs="openLogs"
      @add-whitelist="addWhitelistEntries"
      @remove-whitelist="removeWhitelistEntry"
    />

    <LauncherPanel
      id="launchers"
      v-model:open="launchersOpen"
      number="02"
      title="启动客户端"
      :content-class="productGrid"
    >
      <template #status>
        <span class="pill neutral">已选 {{ visibleClients.length }} 项</span>
      </template>
      <template #actions>
        <button
          class="ghost"
          :aria-expanded="launchersOpen && choosingClients"
          aria-controls="launcher-client-picker"
          @click="toggleClientPicker"
        >
          {{ launchersOpen && choosingClients ? '完成' : '选择客户端' }}
        </button>
      </template>
      <div v-show="choosingClients" id="launcher-client-picker" class="launcher-picker">
        <p class="hint">勾选要显示的客户端。取消勾选只隐藏卡片，不会停止或卸载客户端。</p>
        <div class="launcher-options" role="group" aria-label="要显示的客户端">
          <label v-for="{ id, label } in clientOptions" :key="id" class="launcher-option">
            <input type="checkbox" :checked="shows(id)" @change="updateClientSelection(id, $event)" />
            <span>{{ label }}</span>
          </label>
        </div>
      </div>
      <p v-if="selectionError" class="hint launcher-empty" role="alert">{{ selectionError }}</p>
      <p v-if="!visibleClients.length && !choosingClients" class="hint launcher-empty">
        还没选择客户端。点击「选择客户端」添加到启动区。
      </p>
      <p v-if="visibleClients.length && !proxyReady" class="hint launcher-empty">
        {{ config.enabled ? '请先补齐代理配置，再使用代理启动。' : '代理已关闭。如需代理启动，请在代理配置中启用。' }}
      </p>
      <ProductColumn
        v-if="showCodex"
        title="Codex"
        :show-desktop="shows('codex-desktop')"
        client="codex"
        :info="infoOf('codex')"
        :status="statuses.codex"
        :launch-result="launchResults.codex"
        :traffic-result="trafficResults.codex"
        :busy="busy"
        :can-launch="canLaunch('codex')"
        :proxy-ready="proxyReady"
        @choose="chooseClient('codex')"
        @launch="launchClient('codex')"
        @direct="launchDirectly('codex')"
        @copy="copyLaunchScript('codex')"
        @verify="verifyTraffic('codex')"
        @stop="stopClient('codex')"
      >
        <CliCard
          v-if="shows('codex-cli')"
          title="Codex CLI"
          :installed="codexCliInfo.installed"
          :logged-in="codexCliInfo.loggedIn"
          :path="codexCliInfo.path"
          :version="codexCliInfo.version"
          :warning="codexCliInfo.warning"
          :hint="
            codexCliInfo.bundled
              ? '当前使用桌面端自带的 Codex CLI。'
              : '桌面端会自带 CLI。如果只需要命令行，也可以单独安装官方 Codex CLI。'
          "
          :busy="busy"
          :proxy-ready="proxyReady"
          :installing="operation === 'codexcli'"
          install-label="通过代理安装 Codex CLI"
          launch-label="用代理启动 CLI"
          login-label="打开登录"
          @install="installCodexCli"
          @launch="launchCodexCli"
          @login="loginCodexCli"
          @refresh="refreshCodexCli"
        />
      </ProductColumn>

      <ProductColumn
        v-if="showAntigravity"
        title="Antigravity"
        :show-desktop="shows('antigravity-desktop')"
        client="antigravity"
        :info="infoOf('antigravity')"
        :status="statuses.antigravity"
        :launch-result="launchResults.antigravity"
        :traffic-result="trafficResults.antigravity"
        :busy="busy"
        :can-launch="canLaunch('antigravity')"
        :proxy-ready="proxyReady"
        @choose="chooseClient('antigravity')"
        @launch="launchClient('antigravity')"
        @direct="launchDirectly('antigravity')"
        @copy="copyLaunchScript('antigravity')"
        @verify="verifyTraffic('antigravity')"
        @stop="stopClient('antigravity')"
      >
        <CliCard
          v-if="shows('agy-cli')"
          title="agy CLI"
          :installed="agyInfo.installed"
          :logged-in="agyInfo.loggedIn"
          :path="agyInfo.path"
          :version="agyInfo.version"
          :warning="agyInfo.warning"
          hint="安装、登录和启动都走当前代理，并使用新加坡时区。"
          :busy="busy"
          :proxy-ready="proxyReady"
          :installing="operation === 'install'"
          install-label="通过代理安装 agy"
          launch-label="用代理启动 agy"
          login-label="生成登录链接"
          @install="installAgy"
          @launch="launchAgy"
          @login="loginAgy"
          @refresh="refreshAgy"
        >
          <div
            v-if="operation === 'install' || installProgress?.active"
            class="progress-panel"
          >
            <strong>安装进度</strong>
            <small>{{ installProgress?.detail || '正在通过代理安装 agy…' }}</small>
            <div class="progress-bar">
              <i
                :style="{
                  width: `${installProgress?.percent ?? (installProgress?.downloadedBytes ? 55 : 12)}%`,
                }"
              />
            </div>
          </div>
          <div
            v-if="loginUrl"
            class="login-panel"
          >
            <strong>登录链接</strong>
            <code>{{ loginUrl }}</code>
            <div class="button-row">
              <button
                class="secondary"
                :disabled="busy"
                @click="copyLoginUrl"
              >
                复制链接
              </button>
            </div>
            <div class="whitelist-input-row">
              <input
                v-model="loginCode"
                autocomplete="off"
                placeholder="粘贴授权码或完整回调链接"
                @keydown.enter.prevent="submitLoginCode"
              />
              <button
                class="primary"
                :disabled="busy || !loginCode.trim()"
                @click="submitLoginCode"
              >
                提交授权码
              </button>
            </div>
            <small>不会打开默认浏览器。请自行复制链接，登录后把授权码贴回来。</small>
          </div>
        </CliCard>
      </ProductColumn>
      <ProductColumn
        v-if="showDevin"
        title="Devin"
        show-desktop
        client="devin"
        :info="infoOf('devin')"
        :status="statuses.devin"
        :launch-result="launchResults.devin"
        :traffic-result="trafficResults.devin"
        :busy="busy"
        :can-launch="canLaunch('devin')"
        :proxy-ready="proxyReady"
        @choose="chooseClient('devin')"
        @launch="launchClient('devin')"
        @direct="launchDirectly('devin')"
        @copy="copyLaunchScript('devin')"
        @verify="verifyTraffic('devin')"
        @stop="stopClient('devin')"
      >
        <template #desktop-actions>
          <button v-if="!infoOf('devin').installed" class="ghost" @click="openDevinDownload">
            官方下载
          </button>
        </template>
      </ProductColumn>
    </LauncherPanel>

    <CollaborationCard
      v-if="showCollaboration"
      :collaboration="collaboration"
      :busy="busy"
      @change="setCollaboration"
    />

  </main>
</template>
