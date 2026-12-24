<script setup lang="ts">
import type {
  CodexAppInfo,
  CodexStatus,
  GuiClient,
  LaunchResult,
  TrafficVerificationResult,
} from '../../shared/types'
import { runtimeLabel } from '../composables/useLauncher'

const props = defineProps<{
  client: GuiClient
  info: CodexAppInfo
  status: CodexStatus
  launchResult?: LaunchResult
  trafficResult?: TrafficVerificationResult
  busy: boolean
  canLaunch: boolean
  proxyReady: boolean
  embedded?: boolean
}>()

const emit = defineEmits<{
  choose: []
  launch: []
  direct: []
  copy: []
  verify: []
  stop: []
}>()
</script>

<template>
  <section :class="props.embedded ? 'client-block' : 'card app-card'">
    <div class="card-heading compact">
      <h3>桌面端</h3>
      <span :class="['pill', props.info.isRunning ? 'ok' : props.info.installed ? 'neutral' : 'warn']">
        {{ props.info.isRunning ? '运行中' : props.info.installed ? '未运行' : '未找到' }}
      </span>
    </div>
    <div class="button-row">
      <button
        v-if="props.info.installed"
        class="primary"
        :disabled="props.busy || !props.canLaunch || !props.proxyReady"
        @click="emit('launch')"
      >
        代理启动
      </button>
      <button
        v-if="props.info.installed"
        class="ghost"
        :disabled="props.busy || !props.canLaunch"
        @click="emit('direct')"
      >
        普通启动
      </button>
      <button
        v-if="!props.info.installed"
        class="primary"
        :disabled="props.busy"
        @click="emit('choose')"
      >
        选择应用
      </button>
      <button
        v-if="props.info.isRunning"
        class="ghost"
        :disabled="props.busy"
        @click="emit('stop')"
      >
        退出
      </button>
      <button
        v-if="props.launchResult?.proxyArgsPassed"
        class="ghost"
        :disabled="props.busy"
        @click="emit('verify')"
      >
        验证流量
      </button>
      <slot name="actions" />
    </div>
    <p class="hint">{{ props.info.warning || (props.info.installed ? props.status.message : '') }}</p>
    <p
      v-if="props.trafficResult"
      :class="['inline-warning', { ok: props.trafficResult.verified }]"
    >
      {{ props.trafficResult.message }}
    </p>
    <details v-if="props.info.installed" class="disclosure client-details">
      <summary>应用详情与工具</summary>
      <dl class="facts">
        <div class="wide">
          <dt>应用路径</dt>
          <dd :title="props.info.appPath">{{ props.info.appPath || '未检测到' }}</dd>
        </div>
        <div>
          <dt>版本</dt>
          <dd>{{ props.info.version || '—' }}</dd>
        </div>
        <div>
          <dt>应用类型</dt>
          <dd>{{ runtimeLabel(props.info) }}</dd>
        </div>
      </dl>
      <div class="button-row">
        <button class="ghost" :disabled="props.busy" @click="emit('choose')">更换应用</button>
        <button
          class="ghost"
          :disabled="props.busy || !props.canLaunch || !props.proxyReady"
          @click="emit('copy')"
        >
          复制脚本
        </button>
      </div>
    </details>
  </section>
</template>
