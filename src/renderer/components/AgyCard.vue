<script setup lang="ts">
import type { AgyInfo, AgyInstallProgress } from '../../shared/types'

defineProps<{
  info: AgyInfo
  busy: boolean
  installing: boolean
  proxyReady: boolean
  installProgress?: AgyInstallProgress
  loginUrl: string
  loginCode: string
}>()

const emit = defineEmits<{
  install: []
  launch: []
  login: []
  refresh: []
  copyUrl: []
  submitCode: []
  'update:loginCode': [value: string]
}>()
</script>

<template>
  <article class="card app-card">
    <div class="card-heading">
      <div>
        <p class="section-index">02</p>
        <h2>agy CLI</h2>
      </div>
      <span :class="['pill', info.installed ? 'ok' : 'warn']">
        {{ info.installed ? (info.loggedIn ? '已登录' : '未登录') : '未找到' }}
      </span>
    </div>
    <dl class="facts">
      <div class="wide">
        <dt>路径</dt>
        <dd :title="info.path">{{ info.path || '未检测到' }}</dd>
      </div>
      <div>
        <dt>版本</dt>
        <dd>{{ info.version || '—' }}</dd>
      </div>
      <div>
        <dt>登录状态</dt>
        <dd>{{ info.loggedIn ? '已登录' : '未登录' }}</dd>
      </div>
    </dl>
    <p
      v-if="info.warning"
      class="inline-warning"
    >
      {{ info.warning }}
    </p>
    <p class="hint">
      安装 Antigravity 桌面端不会自动安装 agy。安装、登录和启动都走当前代理，并使用新加坡时区。
    </p>
    <div
      v-if="installing || installProgress?.active"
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
    <div class="button-row">
      <button
        v-if="!info.installed"
        class="primary"
        :disabled="busy || !proxyReady"
        @click="emit('install')"
      >
        {{ installing ? '正在通过代理安装…' : '通过代理安装 agy' }}
      </button>
      <button
        class="primary"
        :disabled="busy || !info.installed || !proxyReady"
        @click="emit('launch')"
      >
        用代理启动 agy
      </button>
      <button
        class="secondary"
        :disabled="busy || !info.installed || !proxyReady"
        @click="emit('login')"
      >
        生成登录链接
      </button>
      <button
        class="ghost"
        :disabled="busy || !info.installed"
        @click="emit('refresh')"
      >
        检查登录状态
      </button>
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
          @click="emit('copyUrl')"
        >
          复制链接
        </button>
      </div>
      <div class="whitelist-input-row">
        <input
          :value="loginCode"
          autocomplete="off"
          placeholder="粘贴授权码或完整回调链接"
          @input="
            emit('update:loginCode', ($event.target as HTMLInputElement).value)
          "
          @keydown.enter.prevent="emit('submitCode')"
        />
        <button
          class="primary"
          :disabled="busy || !loginCode.trim()"
          @click="emit('submitCode')"
        >
          提交授权码
        </button>
      </div>
      <small>不会打开默认浏览器。请自行复制链接，登录后把授权码贴回来。</small>
    </div>
  </article>
</template>
