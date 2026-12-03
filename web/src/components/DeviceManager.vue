<script setup lang="ts">
import { computed, ref } from 'vue'
import type { DeviceDirectory, DeviceView } from '../composables/useDevices'
import type { Translate } from '../i18n/messages'
import UiIcon from './UiIcon.vue'

const props = defineProps<{ open: boolean; directory: DeviceDirectory; t: Translate }>()
const emit = defineEmits<{ close: []; saved: [] }>()

const editing = ref<DeviceView | null>(null)
const draft = ref('')

function beginRename(device: DeviceView) {
  editing.value = device
  draft.value = props.directory.aliasOf(device.id) || (device.isLocal ? '' : device.name)
}
function saveRename() {
  if (!editing.value || !draft.value.trim()) return
  props.directory.rename(editing.value.id, draft.value)
  editing.value = null
  emit('saved')
}
function restoreDefault() {
  if (!editing.value) return
  props.directory.restore(editing.value.id)
  editing.value = null
  emit('saved')
}
const deviceIcon = (d: DeviceView) => props.directory.deviceIcon(d.type)
const platformLabel = (d: DeviceView) => ({ phone: 'iOS / Android', laptop: 'macOS', desktop: 'Windows', tablet: 'Tablet', local: '' })[d.type]
const iconClass = (d: DeviceView) => ({ phone: '', laptop: 'image', desktop: 'desktop', tablet: 'image', local: 'local' })[d.type]
const count = computed(() => props.directory.fromHistory.value.length)
</script>

<template>
  <div v-if="open" class="dm-page" data-testid="device-manager">
    <div class="dm-hero">
      <div class="dm-hero-left">
        <button type="button" class="dm-back" data-action="device-manager-back" :aria-label="t('close')" @click="emit('close')"><UiIcon name="arrow-left" :size="18" /></button>
        <div class="dm-titles">
          <span class="dm-title">{{ t('deviceManager') }}</span>
          <span class="dm-sub">{{ t('deviceManagerSub') }}</span>
        </div>
      </div>
      <button type="button" class="dm-done" data-action="device-manager-done" @click="emit('close')">{{ t('done') }}</button>
    </div>

    <div class="dm-body">
      <div class="dm-tip"><UiIcon name="shield" :size="18" /><span class="dm-tip-text">{{ t('brandPrivacy') }}</span></div>

      <div class="dm-group-head"><span class="group-dot" />{{ t('currentDevice') }}</div>
      <div class="dm-card">
        <span class="dm-ico" :class="iconClass(directory.current.value)"><UiIcon :name="deviceIcon(directory.current.value)" :size="24" /></span>
        <span class="dm-info">
          <span class="dm-name-row">
            <span class="dm-name">{{ directory.current.value.name || directory.current.value.systemName }}</span>
            <span class="dm-badge">{{ t('currentDevice') }}</span>
          </span>
          <span class="dm-sys">{{ t('systemName') }} {{ directory.current.value.systemName }} · {{ platformLabel(directory.current.value) }}</span>
        </span>
        <button type="button" class="dm-edit" data-action="rename-current" @click="beginRename(directory.current.value)"><UiIcon name="edit" :size="14" />{{ t('renameDevice') }}</button>
      </div>

      <div class="dm-group-head muted-dot"><span class="group-dot" />{{ t('otherDevices') }}</div>
      <template v-if="count > 0">
        <div v-for="device in directory.fromHistory.value" :key="device.id" class="dm-card dm-card-plain">
          <span class="dm-ico" :class="[iconClass(device), { 'tint-1': device.tint === 1 }]"><UiIcon :name="deviceIcon(device)" :size="24" /></span>
          <span class="dm-info">
            <span class="dm-name-row"><span class="dm-name">{{ device.name }}</span></span>
            <span class="dm-sys">{{ t('systemName') }} {{ device.systemName }} · {{ platformLabel(device) }}</span>
          </span>
          <button type="button" class="dm-edit" :data-action="`rename-${device.id}`" @click="beginRename(device)"><UiIcon name="edit" :size="14" />{{ t('renameDevice') }}</button>
        </div>
      </template>
      <div v-else class="dm-card dm-card-plain" style="justify-content:center;text-align:center;gap:6px;">
        <UiIcon name="cloud" :size="22" />
        <span class="dm-sys">{{ t('noOtherDevices') }} · {{ t('noOtherDevicesHelp') }}</span>
      </div>

      <div class="dm-foot"><UiIcon name="check" :size="13" />{{ t('deviceAliasNote') }}</div>
    </div>

    <div v-if="editing" class="rd-mask" data-testid="rename-dialog" @click.self="editing = null">
      <div class="rd-dialog">
        <div class="rd-head">
          <span class="rd-ico"><UiIcon name="edit" :size="19" /></span>
          <span class="rd-titles"><span class="rd-title">{{ t('renameTitle') }}</span><span class="rd-sub">{{ t('renameHelp') }}</span></span>
          <button type="button" class="rd-close" :aria-label="t('close')" @click="editing = null"><UiIcon name="close" :size="16" /></button>
        </div>
        <label class="rd-field-label" for="device-name-input">{{ t('deviceNameField') }}</label>
        <div class="rd-input">
          <input id="device-name-input" v-model="draft" type="text" maxlength="24" :placeholder="editing.systemName" data-testid="device-name-input" @keyup.enter="saveRename" />
          <span class="rd-caret" />
          <span class="rd-count">{{ draft.length }} / 24</span>
        </div>
        <div class="rd-sysnote"><UiIcon name="info" :size="13" />{{ t('readSystemName', { name: editing.systemName }) }}</div>
        <p v-if="!draft.trim()" class="rd-error" role="alert">{{ t('nameRequired') }}</p>
        <div class="rd-actions">
          <button type="button" class="rd-btn ghost" data-action="restore-system-name" @click="restoreDefault"><UiIcon name="restore" :size="14" />{{ t('restoreSystemName') }}</button>
          <button type="button" class="rd-btn" @click="editing = null">{{ t('cancel') }}</button>
          <button type="button" class="rd-btn primary" :disabled="!draft.trim()" data-action="save-device-name" @click="saveRename">{{ t('save') }}</button>
        </div>
      </div>
    </div>
  </div>
</template>
