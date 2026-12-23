<script setup lang="ts">
import type { CodexProxyConfig } from '../../shared/types'

defineProps<{
  config: CodexProxyConfig
  busy: boolean
  testing: boolean
  detecting: boolean
  isAuthProxy: boolean
  configValid: boolean
  proxyAddress: string
  backendProxyAddress: string
  whitelistInput: string
}>()

const emit = defineEmits<{
  'update:whitelistInput': [value: string]
  test: []
  detect: []
  logs: []
  addWhitelist: []
  removeWhitelist: [index: number]
}>()
</script>

<template>
  <section class="card proxy-card">
    <div class="card-heading">
      <div>
        <p class="section-index">01</p>
        <h2>代理配置</h2>
      </div>
      <label class="switch">
        <input
          v-model="config.enabled"
          type="checkbox"
        />
        <span />
        <b>{{ config.enabled ? '已启用' : '已关闭' }}</b>
      </label>
    </div>

    <div :class="['form-grid', { muted: !config.enabled }]">
      <label>
        <span>协议</span>
        <select
          v-model="config.protocol"
          :disabled="!config.enabled"
        >
          <option value="socks5">SOCKS5</option>
          <option value="http">HTTP</option>
          <option value="httpsauth">HTTPS（账号密码）</option>
        </select>
      </label>
      <label class="host-field">
        <span>主机</span>
        <input
          v-model.trim="config.host"
          :disabled="!config.enabled"
          autocomplete="off"
        />
      </label>
      <label>
        <span>端口</span>
        <input
          v-model.number="config.port"
          :disabled="!config.enabled"
          type="number"
          min="1"
          max="65535"
        />
      </label>
      <template v-if="isAuthProxy">
        <label class="host-field">
          <span>账号</span>
          <input
            v-model="config.username"
            :disabled="!config.enabled"
            autocomplete="off"
          />
        </label>
        <label class="host-field">
          <span>密码</span>
          <input
            v-model="config.password"
            :disabled="!config.enabled"
            type="password"
            autocomplete="off"
          />
        </label>
        <p class="full field-note">
          启动器会在本机打开临时转发端口，由它连接上述 HTTPS
          代理并附带账号密码。客户端只连这个本机端口；启动器退出后不会回退直连。
        </p>
      </template>
      <div class="full built-in-bypass">
        <span class="field-label">内置直连规则</span>
        <code>{{ config.bypassList }}</code>
      </div>
      <div class="full whitelist-editor">
        <span class="field-label">直连白名单 · 自动保存</span>
        <div class="whitelist-input-row">
          <input
            :value="whitelistInput"
            :disabled="!config.enabled"
            autocomplete="off"
            placeholder="https://example.com、192.168.1.20 或 *.example.lan"
            @input="
              emit(
                'update:whitelistInput',
                ($event.target as HTMLInputElement).value,
              )
            "
            @keydown.enter.prevent="emit('addWhitelist')"
          />
          <button
            class="secondary"
            type="button"
            :disabled="!config.enabled || !whitelistInput.trim()"
            @click="emit('addWhitelist')"
          >
            添加
          </button>
        </div>
        <ul
          v-if="config.whitelist.length"
          class="whitelist-list"
        >
          <li
            v-for="(entry, index) in config.whitelist"
            :key="entry"
          >
            <code>{{ entry }}</code>
            <button
              type="button"
              :aria-label="`删除白名单 ${entry}`"
              :disabled="!config.enabled"
              @click="emit('removeWhitelist', index)"
            >
              ×
            </button>
          </li>
        </ul>
      </div>
    </div>

    <div class="toggles">
      <label>
        <input
          v-model="config.closeExistingInstance"
          type="checkbox"
        />
        启动前退出已有实例
      </label>
      <label>
        <input
          v-model="config.enableDebugLog"
          type="checkbox"
        />
        调试日志与 Chromium net-log
      </label>
    </div>

    <div class="address-preview">
      <span>将使用</span>
      <code>--proxy-server={{ proxyAddress }}</code>
      <code>后台 / agy: HTTP(S)_PROXY={{ backendProxyAddress }}</code>
    </div>
    <div class="button-row">
      <button
        class="secondary"
        :disabled="busy || !config.enabled || !configValid"
        @click="emit('test')"
      >
        {{ testing ? '测试中…' : '测试代理' }}
      </button>
      <button
        class="ghost"
        :disabled="busy"
        @click="emit('detect')"
      >
        {{ detecting ? '检测中…' : '重新检测客户端' }}
      </button>
      <button
        class="ghost"
        :disabled="busy"
        @click="emit('logs')"
      >
        打开日志目录
      </button>
    </div>
  </section>
</template>
