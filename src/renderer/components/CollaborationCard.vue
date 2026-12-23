<script setup lang="ts">
import type { CollaborationStatus } from '../../shared/types'

const props = defineProps<{
  collaboration: CollaborationStatus
  busy: boolean
}>()

const emit = defineEmits<{
  change: [codexToAgy: boolean, agyToCodex: boolean]
}>()

function pillLabel(): string {
  if (props.collaboration.codexToAgy && props.collaboration.agyToCodex) {
    return '双向已接通'
  }
  if (props.collaboration.codexToAgy) return 'Codex → agy'
  if (props.collaboration.agyToCodex) return 'agy → Codex'
  return '未接通'
}
</script>

<template>
  <section class="card launch-card">
    <div class="card-heading">
      <div>
        <p class="section-index">03</p>
        <h2>协作</h2>
      </div>
      <span :class="['pill', collaboration.enabled ? 'ok' : 'neutral']">
        {{ pillLabel() }}
      </span>
    </div>
    <p class="lede compact">
      {{ collaboration.message }}
    </p>
    <div class="direction-list">
      <label class="direction-row">
        <span>
          <strong>Codex 调用 agy</strong>
          <small>Codex 通过 MCP 把任务交给 agy，结果回到 Codex。</small>
        </span>
        <span class="switch">
          <input
            type="checkbox"
            :checked="collaboration.codexToAgy"
            :disabled="
              busy || !collaboration.available || !collaboration.agyLoggedIn
            "
            @change="
              emit(
                'change',
                ($event.target as HTMLInputElement).checked,
                collaboration.agyToCodex,
              )
            "
          />
          <span />
        </span>
      </label>
      <label class="direction-row">
        <span>
          <strong>agy 调用 Codex</strong>
          <small>agy 通过 MCP 把任务交给本机 Codex CLI，可指定模型和 effort。</small>
        </span>
        <span class="switch">
          <input
            type="checkbox"
            :checked="collaboration.agyToCodex"
            :disabled="
              busy ||
              !collaboration.available ||
              !collaboration.agyLoggedIn ||
              !collaboration.codexCliFound
            "
            @change="
              emit(
                'change',
                collaboration.codexToAgy,
                ($event.target as HTMLInputElement).checked,
              )
            "
          />
          <span />
        </span>
      </label>
    </div>
    <ul class="check-list">
      <li :class="{ done: collaboration.codexInstalled }">Codex 桌面端</li>
      <li :class="{ done: collaboration.codexCliFound }">Codex CLI</li>
      <li :class="{ done: collaboration.agyInstalled }">agy CLI</li>
      <li :class="{ done: collaboration.agyLoggedIn }">agy 已登录</li>
      <li :class="{ done: collaboration.forwardMcpConfigured }">
        Codex → agy 已写入
      </li>
      <li :class="{ done: collaboration.reverseMcpConfigured }">
        agy → Codex 已写入
      </li>
    </ul>
    <p class="hint">
      两个方向可以同时打开。接通后请用本启动器重新启动对应客户端，并保持启动器运行。
    </p>
  </section>
</template>
