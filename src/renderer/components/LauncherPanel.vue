<script setup lang="ts">
defineProps<{ id: string; number: string; title: string; contentClass?: string | string[] }>()
const open = defineModel<boolean>('open', { default: false })
</script>

<template>
  <section class="card launcher-panel" :aria-labelledby="`${id}-heading`">
    <div class="launcher-panel-header">
      <h2 :id="`${id}-heading`" class="launcher-panel-heading">
        <button
          class="launcher-panel-toggle"
          type="button"
          :aria-expanded="open"
          :aria-controls="`${id}-content`"
          @click="open = !open"
        >
          <span class="section-index" aria-hidden="true">{{ number }}</span>
          <span>{{ title }}</span>
          <slot name="status" />
          <span class="panel-chevron" aria-hidden="true" />
        </button>
      </h2>
      <div v-if="$slots.actions" class="launcher-panel-actions"><slot name="actions" /></div>
    </div>
    <slot name="feedback" />
    <div v-show="open" :id="`${id}-content`" class="launcher-panel-content" :class="contentClass">
      <slot />
    </div>
  </section>
</template>
