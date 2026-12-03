<script setup lang="ts">
import type { HistoryDetail, HistoryItem, ImageData } from '../types'
import type { ClipboardError } from '../api/errors'
import type { Locale, Translate } from '../i18n/messages'
import { formatBytes, formatDate } from '../composables/format'
import type { DeviceView } from '../composables/useDevices'
import ErrorNotice from './ErrorNotice.vue'
import UiIcon from './UiIcon.vue'

const props = defineProps<{ item: HistoryItem | null; detail: HistoryDetail | null; image: ImageData | null; loading: boolean; error: ClipboardError | null; busy: boolean; locale: Locale; t: Translate; getDevice: (item: HistoryItem) => DeviceView; deviceIcon: (type: DeviceView['type']) => 'phone' | 'laptop' | 'desktop' | 'tablet' | 'shield' }>()
const kindKey = (): 'text' | 'image' | 'link' => {
  const text = props.item?.preview ?? ''
  return props.item?.kind === 'image' ? 'image' : /^https?:\/\//i.test(text) ? 'link' : 'text'
}
const emit = defineEmits<{ copy: []; pin: []; delete: []; retry: []; back: [] }>()
</script>

<template>
  <section class="detail-panel" :aria-label="t('details')">
    <div class="detail-head">
      <button type="button" class="mobile-back" @click="emit('back')">{{ t('showHistory') }}</button>
      <span>{{ t('selected') }}</span>
      <span v-if="item" class="src-tag" data-testid="source-device" :class="`dev-${getDevice(item).type}`">
        <UiIcon :name="deviceIcon(getDevice(item).type)" :size="12" />{{ t('fromDevice', { name: getDevice(item).isLocal ? t('thisDevice') : getDevice(item).name }) }}
      </span>
      <span v-if="item?.pinned" class="detail-pinned"><UiIcon name="pin" :size="12" />{{ t('pinned') }}</span>
    </div>

    <div v-if="!item" class="detail-empty">
      <span class="empty-mark"><UiIcon name="copy" :size="24" /></span>
      <h2 class="empty-title">{{ t('selectEntry') }}</h2>
      <p class="empty-help">{{ t('selectEntryHelp') }}</p>
    </div>

    <template v-else>
      <div class="detail-body">
        <div v-if="error" class="detail-error">
          <ErrorNotice :error="error" :t="t" />
          <button type="button" class="state-action" @click="emit('retry')">{{ t('retry') }}</button>
        </div>
        <div v-else-if="loading" class="preview-box preview-loading" role="status"><span class="loading-dot" />{{ t('loading') }}</div>
        <pre v-else-if="item.kind === 'text'" data-testid="full-text" class="preview-box preview-text">{{ detail?.text ?? '' }}</pre>
        <div v-else class="preview-box preview-image">
          <img v-if="image" :src="image.dataUrl" :alt="t('imagePlaceholder')" />
          <span v-else class="preview-placeholder"><UiIcon name="image" :size="20" />{{ t('imagePlaceholder') }}</span>
        </div>

        <p class="detail-meta">
          {{ t('lastCopiedAt') }} · {{ formatDate(item.lastCopiedAt, locale) }}<span class="meta-dot">·</span>{{ t('copyCount') }} {{ item.copyCount }}<span class="meta-dot">·</span>{{ formatBytes(item.byteSize) }}<span v-if="item.kind === 'image'" class="meta-dot">·</span><span v-if="item.kind === 'image'">{{ item.width }} × {{ item.height }}</span>
        </p>

        <div class="type-card">
          <span class="type-card-ico" :class="item.kind"><UiIcon :name="kindKey()" :size="17" /></span>
          <span class="type-col">
            <span class="type-name">{{ t(item.kind === 'image' ? 'image' : kindKey() === 'link' ? 'link' : 'text') }}</span>
            <span class="type-sub">{{ t('savedToHistory') }}</span>
          </span>
        </div>
      </div>

      <div class="detail-actions">
        <button type="button" class="primary-action" :disabled="busy" data-action="copy-entry" @click="emit('copy')"><UiIcon name="copy" :size="14" />{{ t('copiedContent') }}</button>
        <p class="key-hint">{{ t('keyboardHint') }}</p>
        <div class="secondary-actions">
          <button type="button" :disabled="busy" data-action="pin-entry" @click="emit('pin')"><UiIcon name="pin" :size="13" />{{ t(item.pinned ? 'unpin' : 'pin') }}</button>
          <span class="action-dot">·</span>
          <button type="button" class="danger-link" :disabled="busy" data-action="delete-entry" @click="emit('delete')"><UiIcon name="trash" :size="13" />{{ t('delete') }}</button>
        </div>
      </div>
    </template>
  </section>
</template>
