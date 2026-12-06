<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { version } from '../package.json'
import { ElConfigProvider } from 'element-plus'
import zhCn from 'element-plus/es/locale/lang/zh-cn'
import en from 'element-plus/es/locale/lang/en'
import type { ClipboardApi, ClipboardSettings } from './types'
import { createClipboardApi } from './api/clipboard'
import { createPreviewApi, isExplicitPreview } from './api/preview'
import { useClipboardHistory } from './composables/useClipboardHistory'
import { useAppearance } from './composables/useAppearance'
import { useHistoryKeyboard } from './composables/useHistoryKeyboard'
import { useDevices } from './composables/useDevices'
import { formatBytes } from './composables/format'
import StatusChips from './components/StatusChips.vue'
import StatusNotices from './components/StatusNotices.vue'
import HistoryFilters from './components/HistoryFilters.vue'
import HistoryList from './components/HistoryList.vue'
import HistoryDetail from './components/HistoryDetail.vue'
import SettingsDialog from './components/SettingsDialog.vue'
import DeviceManager from './components/DeviceManager.vue'
import ConfirmDialog from './components/ConfirmDialog.vue'
import ErrorNotice from './components/ErrorNotice.vue'
import UiIcon from './components/UiIcon.vue'

const props = defineProps<{ api?: ClipboardApi }>()
let previewStorage: Pick<Storage, 'getItem' | 'setItem'> | undefined
try { previewStorage = window.localStorage } catch { /* Host or preview storage can be unavailable. */ }
const api = props.api ?? (isExplicitPreview(window.location.search) ? createPreviewApi(previewStorage) : createClipboardApi())
const history = useClipboardHistory(api)
const { t, locale, theme, showStatsBanner, setLocale, setTheme, setShowStatsBanner } = useAppearance()
const {
  mode, query, kind, pinnedOnly, date, page, pageCount, items, total, selectedId, selectedItem, detail,
  selectedImage, thumbnails, settings, status, paused, isRecording, protocolRequired, listLoading,
  detailLoading, busy, listError, detailError, settingsError, statusError, eventsError, operationError,
  feedback, confirmation,
} = history
const settingsOpen = ref(false)
const deviceManagerOpen = ref(false)
const mobileDetail = ref(false)
const filters = ref<InstanceType<typeof HistoryFilters>>()
const filtered = computed(() => !!query.value || kind.value !== 'all' || pinnedOnly.value)
const uiLocale = computed(() => locale.value === 'en-US' ? en : zhCn)

const devices = useDevices(items, computed(() => t('thisDevice')))

// Today's type breakdown for the hero card (from the current filtered day page).
const heroStats = computed(() => {
  let text = 0; let image = 0; let link = 0
  for (const item of items.value) {
    if (item.kind === 'image') image++
    else if (/^https?:\/\//i.test(item.preview)) link++
    else text++
  }
  return { text, image, link, total: status.value?.totalEntries ?? total.value }
})

useHistoryKeyboard({ move: delta => history.moveSelection(delta), copy: () => history.copySelected(), focusSearch: () => { void filters.value?.focus() }, isBlocked: () => settingsOpen.value || deviceManagerOpen.value || confirmation.value !== null || busy.value })
onMounted(() => { void history.initialize() })
async function saveSettings(patch: Partial<ClipboardSettings>) { if (await history.saveSettings(patch)) settingsOpen.value = false }
function showPreview() { const url = new URL(window.location.href); url.searchParams.set('preview', '1'); window.location.assign(url.toString()) }
function select(id: string) { mobileDetail.value = true; void history.select(id) }
function openDeviceManager() { settingsOpen.value = false; deviceManagerOpen.value = true }
// Sync entry points: host will deep-link to its settings once a read-only sync-status
// command + open-settings bridge are exposed. Until then they are informative (see title tooltip).
function openSyncSettings() { /* no-op: display-only until host exposes sync settings bridge */ }
</script>

<template>
  <ElConfigProvider :locale="uiLocale" size="small">
    <main class="clipboard-app flex flex-col w-full h-full min-h-0" :data-mode="mode" :data-theme="theme">
      <header class="app-header">
        <!-- Violet gradient brand hero -->
        <div class="brand-hero">
          <div class="brand-main">
            <span class="brand-logo"><UiIcon name="history" :size="26" /></span>
            <div class="brand-text">
              <h1 class="app-title">{{ t('title') }}</h1>
              <p class="brand-tagline">{{ t('brandTagline') }}</p>
              <p class="brand-privacy">{{ t('brandPrivacy') }}</p>
            </div>
          </div>
          <div class="sync-entries">
            <button type="button" class="sync-entry" data-action="open-sync-settings" :title="t('syncHint')" @click="openSyncSettings">
              <span class="sync-dot" /><span class="sync-name">{{ t('crossDeviceSync') }}</span><span class="sync-state">· {{ t('notEnabled') }}</span><UiIcon name="chevron-right" :size="13" class="sync-arrow" />
            </button>
            <button type="button" class="sync-entry" data-action="open-handoff-settings" :title="t('syncHint')" @click="openSyncSettings">
              <span class="sync-dot" /><span class="sync-name">{{ t('crossDeviceHandoff') }}</span><span class="sync-state">· {{ t('notEnabled') }}</span><UiIcon name="chevron-right" :size="13" class="sync-arrow" />
            </button>
          </div>
        </div>

        <!-- Toolbar: search + filters + loud recording switch + settings -->
        <div class="command-bar">
          <HistoryFilters ref="filters" :query="query" :kind="kind" :pinned-only="pinnedOnly" :date="date" :t="t" :locale="locale" @query="history.setQuery" @kind="history.setKind" @pinned="history.setPinnedOnly" @date="history.setDate" />
          <StatusChips :mode="mode" :status="status" :paused="paused" :is-recording="isRecording" :busy="busy" :t="t" @toggle="history.togglePaused()" />
          <button type="button" class="text-link settings-entry" data-action="open-settings" @click="settingsOpen = true"><UiIcon name="settings" :size="14" /><span>{{ t('settings') }}</span></button>
        </div>

        <StatusNotices :mode="mode" :status="status" :paused="paused" :protocol-required="protocolRequired" :status-failed="statusError !== null" :events-failed="eventsError !== null" :t="t" @retry="history.refreshStatus(); history.refresh()" @preview="showPreview" />

        <!-- Pause banner: shown while recording is paused -->
        <div v-if="paused && mode === 'host'" class="pause-tip" data-testid="pause-banner">
          <UiIcon name="shield" :size="20" class="pause-tip-icon" />
          <span class="pause-tip-body"><span class="pause-tip-title">{{ t('pauseTipTitle') }}</span><span class="pause-tip-help">{{ t('pauseTipHelp') }}</span></span>
          <button type="button" class="pause-tip-btn" data-action="resume-recording" :disabled="busy" @click="history.togglePaused()">{{ t('resumeNow') }}</button>
        </div>

        <!-- Hero stats card -->
        <div v-if="showStatsBanner" class="hero-card" data-testid="hero-stats">
          <span class="hero-icon"><UiIcon name="history" :size="26" /></span>
          <span class="hero-copy">
            <span class="hero-title">{{ t('todaySaved', { count: heroStats.total }) }}</span>
            <span class="hero-sub">{{ t('typeBreakdown', { text: heroStats.text, image: heroStats.image, link: heroStats.link }) }}</span>
          </span>
          <span class="hero-stats">
            <span class="hero-stat text"><span class="hero-stat-num">{{ heroStats.text }}</span><span class="hero-stat-label">{{ t('text') }}</span></span>
            <span class="hero-stat image"><span class="hero-stat-num">{{ heroStats.image }}</span><span class="hero-stat-label">{{ t('image') }}</span></span>
            <span class="hero-stat link"><span class="hero-stat-num">{{ heroStats.link }}</span><span class="hero-stat-label">{{ t('link') }}</span></span>
          </span>
          <button type="button" class="hero-close" data-action="hide-stats-banner" :title="t('hideStatsBanner')" :aria-label="t('hideStatsBanner')" @click="setShowStatsBanner(false)"><UiIcon name="close" :size="14" /></button>
        </div>

        <div class="inline-alerts">
          <div v-if="operationError && !confirmation && !settingsOpen" class="alert alert-error"><ErrorNotice :error="operationError" :t="t" compact /></div>
          <div v-else-if="feedback && !confirmation && !settingsOpen" class="alert alert-ok" role="status"><UiIcon name="check" :size="13" />{{ t(feedback.key, { count: feedback.count ?? 0 }) }}</div>
        </div>
      </header>

      <div class="workspace-grid" :class="{ 'show-detail': mobileDetail }">
        <HistoryList :items="items" :total="total" :page="page" :page-count="pageCount" :page-size="history.pageSize" :selected-id="selectedId" :thumbnails="thumbnails" :loading="listLoading" :error="listError" :filtered="filtered" :locale="locale" :t="t" :get-device="devices.getDevice" :device-icon="devices.deviceIcon" @select="select" @page="history.setPage" @retry="history.refresh" />
        <HistoryDetail :item="selectedItem" :detail="detail" :image="selectedImage" :loading="detailLoading" :error="detailError" :busy="busy" :locale="locale" :t="t" :get-device="devices.getDevice" :device-icon="devices.deviceIcon" @copy="history.copySelected" @pin="history.togglePin()" @delete="history.requestDelete()" @retry="history.select(selectedId)" @back="mobileDetail = false" />
      </div>

      <footer class="status-bar">
        <span class="status-hint" :title="t('localHelp')"><UiIcon name="info" :size="12" /><span class="truncate">{{ t('localHelp') }}</span></span>
        <span class="status-spacer" />
        <span class="status-metrics">
          <span v-if="status" class="whitespace-nowrap">{{ status.totalEntries }} {{ t('entries') }} · {{ formatBytes(status.storageBytes) }}</span>
          <span class="status-shortcut whitespace-nowrap">{{ t('shortcut') }}</span>
        </span>
        <span class="status-divider" />
        <button type="button" class="text-link danger" :disabled="busy || (status?.totalEntries ?? total) === 0" data-action="clear-history" @click="history.requestClear()"><UiIcon name="trash" :size="12" /><span>{{ t('clear') }}</span></button>
        <span class="version">v{{ version }}</span>
      </footer>

      <SettingsDialog :open="settingsOpen" :settings="settings" :busy="busy" :error="operationError ?? settingsError" :locale="locale" :theme="theme" :show-stats-banner="showStatsBanner" :t="t" @stats-banner="setShowStatsBanner" @close="settingsOpen = false" @save="saveSettings" @locale="setLocale(locale === 'zh-CN' ? 'en-US' : 'zh-CN')" @theme="setTheme(theme === 'dark' ? 'light' : 'dark')" @device-manager="openDeviceManager" />
      <DeviceManager :open="deviceManagerOpen" :directory="devices" :t="t" @close="deviceManagerOpen = false" @saved="history.refresh()" />
      <ConfirmDialog :confirmation="confirmation" :busy="busy" :error="operationError" :t="t" @cancel="history.cancelConfirmation" @confirm="history.confirmAction" @include-pinned="history.setClearIncludePinned" @scope="history.setClearScope" @range="history.setClearRange" />
    </main>
  </ElConfigProvider>
</template>
