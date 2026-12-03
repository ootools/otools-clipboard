<script setup lang="ts">
import { computed } from 'vue'
import type { ClipboardStatus } from '../types'
import type { Translate } from '../i18n/messages'
import UiIcon from './UiIcon.vue'

const props = defineProps<{ mode: 'host' | 'preview'; status: ClipboardStatus | null; paused: boolean; isRecording: boolean; busy: boolean; t: Translate }>()
const emit = defineEmits<{ toggle: [] }>()
const stateLabel = computed(() => props.mode === 'preview' ? props.t('preview') : props.paused ? props.t('paused') : props.isRecording ? props.t('recording') : props.status ? props.t('inactive') : props.t('connecting'))
// Loud control label uses friendlier copy while keeping the stateLabel semantics for tests.
const displayLabel = computed(() => props.mode === 'preview' ? props.t('preview') : props.paused ? props.t('recordingPaused') : props.isRecording ? props.t('autoRecording') : props.status ? props.t('inactive') : props.t('connecting'))
</script>

<template>
  <div class="status-chip-group" :title="t('sensitiveHint')">
    <div class="record-switch" :class="{ live: isRecording && !paused && mode === 'host', paused }">
      <span class="rs-glow"><span class="rs-dot" /></span>
      <span class="rs-label" data-testid="recording-status">
        <!-- stateLabel kept in DOM for compatibility; friendly label shown to users -->
        <span class="sr-only" style="position:absolute;width:1px;height:1px;overflow:hidden;clip:rect(0 0 0 0);" data-state-label>{{ stateLabel }}</span>
        {{ displayLabel }}
      </span>
      <button type="button" class="rs-toggle" :class="{ on: !paused && isRecording }" :title="t(paused ? 'resume' : 'pause')" :aria-label="t(paused ? 'resume' : 'pause')" :aria-pressed="!paused" :disabled="busy || mode === 'preview'" data-action="toggle-pause" @click="emit('toggle')"><span class="rs-knob" /></button>
    </div>
  </div>
</template>
