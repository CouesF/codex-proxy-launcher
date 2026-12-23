<script setup lang="ts">
import type {
  CodexAppInfo,
  CodexStatus,
  GuiClient,
  LaunchResult,
  TrafficVerificationResult,
} from '../../shared/types'
import { clientLabel, runtimeLabel } from '../composables/useLauncher'

const props = defineProps<{
  client: GuiClient
  info: CodexAppInfo
  status: CodexStatus
  launchResult?: LaunchResult
  trafficResult?: TrafficVerificationResult
  busy: boolean
  canLaunch: boolean
  proxyReady: boolean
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
  <article class="card app-card">
    <div class="card-heading">
      <div>
        <p class="section-index">02</p>
        <h2>{{ clientLabel(props.client) }}</h2>
      </div>
      <span :class="['pill', props.info.installed ? 'ok' : 'warn']">
        {{ props.info.installed ? '已安装' : '未找到' }}
      </span>
    </div>
    <dl class="facts">
      <div class="wide">
        <dt>应用路径</dt>
        <dd :title="props.info.appPath">
          {{ props.info.appPath || '未检测到' }}
        </dd>
      </div>
      <div>
        <dt>运行状态</dt>
        <dd>
          <span :class="['status-dot', { active: props.info.isRunning }]" />
          {{
            props.info.isRunning
              ? `运行中 · PID ${props.info.pidList.join(', ')}`
              : '未运行'
          }}
        </dd>
      </div>
      <div>
        <dt>版本</dt>
        <dd>{{ props.info.version || '—' }}</dd>
      </div>
      <div>
        <dt>应用类型</dt>
        <dd>{{ runtimeLabel(props.info) }}</dd>
      </div>
      <div>
        <dt>启动状态</dt>
        <dd>{{ props.status.message }}</dd>
      </div>
    </dl>
    <p
      v-if="props.info.warning"
      class="inline-warning"
    >
      {{ props.info.warning }}
    </p>
    <div class="button-row">
      <button
        class="primary"
        :disabled="props.busy || !props.canLaunch || !props.proxyReady"
        @click="emit('launch')"
      >
        代理启动
      </button>
      <button
        class="secondary"
        :disabled="props.busy || !props.canLaunch"
        @click="emit('direct')"
      >
        普通启动
      </button>
      <button
        class="ghost"
        :disabled="props.busy"
        @click="emit('choose')"
      >
        手动选择
      </button>
      <button
        class="ghost"
        :disabled="props.busy || !props.canLaunch || !props.proxyReady"
        @click="emit('copy')"
      >
        复制脚本
      </button>
      <button
        class="ghost"
        :disabled="props.busy || !props.launchResult?.proxyArgsPassed"
        @click="emit('verify')"
      >
        验证流量
      </button>
      <button
        class="danger"
        :disabled="props.busy || !props.info.isRunning"
        @click="emit('stop')"
      >
        退出
      </button>
    </div>
    <p
      v-if="props.trafficResult"
      :class="['inline-warning', { ok: props.trafficResult.verified }]"
    >
      {{ props.trafficResult.message }}
    </p>
  </article>
</template>
