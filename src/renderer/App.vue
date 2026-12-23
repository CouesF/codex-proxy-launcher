<script setup lang="ts">
import AgyCard from './components/AgyCard.vue'
import CollaborationCard from './components/CollaborationCard.vue'
import GuiClientCard from './components/GuiClientCard.vue'
import ProxyCard from './components/ProxyCard.vue'
import { useLauncher } from './composables/useLauncher'
import type { GuiClient } from '../shared/types'

const {
  config,
  agyInfo,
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
  setCollaboration,
  openLogs,
  addWhitelistEntries,
  removeWhitelistEntry,
} = useLauncher()

const clients: GuiClient[] = ['codex', 'antigravity']
</script>

<template>
  <div
    class="titlebar"
    aria-hidden="true"
    data-tauri-drag-region
  >
    <span data-tauri-drag-region>代理启动器</span>
  </div>
  <main class="shell">
    <header class="hero">
      <div>
        <p class="eyebrow">{{ platformLabel }} · 本机客户端</p>
        <h1>代理启动器</h1>
        <p class="lede">
          用同一套代理启动 Codex、Antigravity 和 agy。协作按本机实际安装情况显示。
        </p>
      </div>
      <div
        class="status-strip"
        aria-label="当前状态"
      >
        <span :class="['pill', config.enabled ? 'ok' : 'neutral']">
          {{ config.enabled ? '代理已启用' : '代理已关闭' }}
        </span>
        <span :class="['pill', agyInfo.loggedIn ? 'ok' : 'neutral']">
          {{
            agyInfo.installed
              ? agyInfo.loggedIn
                ? 'agy 已登录'
                : 'agy 未登录'
              : '未安装 agy'
          }}
        </span>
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
      @update:whitelist-input="whitelistInput = $event"
      @test="testProxy"
      @detect="detectAll"
      @logs="openLogs"
      @add-whitelist="addWhitelistEntries"
      @remove-whitelist="removeWhitelistEntry"
    />

    <section class="client-grid">
      <GuiClientCard
        v-for="client in clients"
        :key="client"
        :client="client"
        :info="infoOf(client)"
        :status="statuses[client]"
        :launch-result="launchResults[client]"
        :traffic-result="trafficResults[client]"
        :busy="busy"
        :can-launch="canLaunch(client)"
        :proxy-ready="proxyReady"
        @choose="chooseClient(client)"
        @launch="launchClient(client)"
        @direct="launchDirectly(client)"
        @copy="copyLaunchScript(client)"
        @verify="verifyTraffic(client)"
        @stop="stopClient(client)"
      />
      <AgyCard
        :info="agyInfo"
        :busy="busy"
        :installing="operation === 'install'"
        :proxy-ready="proxyReady"
        :install-progress="installProgress"
        :login-url="loginUrl"
        :login-code="loginCode"
        @install="installAgy"
        @launch="launchAgy"
        @login="loginAgy"
        @refresh="refreshAgy"
        @copy-url="copyLoginUrl"
        @submit-code="submitLoginCode"
        @update:login-code="loginCode = $event"
      />
    </section>

    <CollaborationCard
      v-if="showCollaboration"
      :collaboration="collaboration"
      :busy="busy"
      @change="setCollaboration"
    />

    <footer>
      <span>代理测试：{{ proxyTest?.message || '尚未测试' }}</span>
      <span>不修改客户端安装包 · 不注入 · 不安装证书</span>
    </footer>
  </main>
</template>
