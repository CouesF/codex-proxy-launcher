<script setup lang="ts">
defineProps<{
  title: string
  installed: boolean
  loggedIn: boolean
  path?: string
  version?: string
  warning?: string
  hint: string
  busy: boolean
  proxyReady: boolean
  installing?: boolean
  installLabel: string
  launchLabel: string
  loginLabel: string
}>()

const emit = defineEmits<{
  install: []
  launch: []
  login: []
  refresh: []
}>()
</script>

<template>
  <section class="client-block">
    <div class="card-heading compact">
      <h3>{{ title }}</h3>
      <span :class="['pill', installed ? (loggedIn ? 'ok' : 'warn') : 'warn']">
        {{ installed ? (loggedIn ? '已登录' : '未登录') : '未找到' }}
      </span>
    </div>
    <div class="button-row">
      <button
        v-if="!installed"
        class="primary"
        :disabled="busy || !proxyReady"
        @click="emit('install')"
      >
        {{ installing ? '正在安装…' : installLabel }}
      </button>
      <button
        v-if="installed"
        :class="loggedIn ? 'primary' : 'ghost'"
        :disabled="busy || !proxyReady"
        @click="emit('launch')"
      >
        {{ launchLabel }}
      </button>
      <button
        v-if="installed"
        :class="loggedIn ? 'ghost' : 'primary'"
        :disabled="busy || !proxyReady"
        @click="emit('login')"
      >
        {{ loginLabel }}
      </button>
      <button
        v-if="installed"
        class="ghost"
        :disabled="busy"
        @click="emit('refresh')"
      >
        检查登录
      </button>
    </div>
    <slot />
    <p v-if="warning || !installed" class="hint">{{ warning || hint }}</p>
    <details v-if="installed" class="disclosure client-details">
      <summary>CLI 详情</summary>
      <dl class="facts">
        <div class="wide">
          <dt>路径</dt>
          <dd :title="path">{{ path || '未检测到' }}</dd>
        </div>
        <div>
          <dt>版本</dt>
          <dd>{{ version || '—' }}</dd>
        </div>
      </dl>
      <p class="hint">{{ hint }}</p>
    </details>
  </section>
</template>
