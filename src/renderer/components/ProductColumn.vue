<script setup lang="ts">
import type {
  CodexAppInfo,
  CodexStatus,
  GuiClient,
  LaunchResult,
  TrafficVerificationResult,
} from '../../shared/types'
import GuiClientCard from './GuiClientCard.vue'

defineProps<{
  title: string
  showDesktop: boolean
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
  <article class="card product-card">
    <div class="card-heading">
      <h3>{{ title }}</h3>
    </div>
    <GuiClientCard
      v-if="showDesktop"
      :client="client"
      :info="info"
      :status="status"
      :launch-result="launchResult"
      :traffic-result="trafficResult"
      :busy="busy"
      :can-launch="canLaunch"
      :proxy-ready="proxyReady"
      embedded
      @choose="emit('choose')"
      @launch="emit('launch')"
      @direct="emit('direct')"
      @copy="emit('copy')"
      @verify="emit('verify')"
      @stop="emit('stop')"
    >
      <template #actions><slot name="desktop-actions" /></template>
    </GuiClientCard>
    <slot />
  </article>
</template>
