import { computed, ref, watch, type Ref } from 'vue'
import type { DeviceType, HistoryItem, SourceDevice } from '../types'

export interface DeviceView {
  id: string
  name: string
  type: DeviceType
  tint: number
  systemName: string
  isLocal: boolean
}

const STORAGE_KEY = 'otools-clipboard:device-aliases'
const PLATFORM: DeviceType = (() => {
  if (typeof navigator === 'undefined') return 'local'
  const ua = navigator.userAgent
  if (/iPhone|iPod/i.test(ua)) return 'phone'
  if (/iPad|Android.*Tablet/i.test(ua)) return 'tablet'
  if (/Android|Mobile/i.test(ua)) return 'phone'
  if (/Mac OS X|Macintosh/i.test(ua)) return 'laptop'
  if (/Windows/i.test(ua)) return 'desktop'
  return 'local'
})()

/** Best-effort local system name. Host will expose a proper name via sync API later. */
function detectSystemName(): string {
  if (typeof navigator === 'undefined') return 'This device'
  const ua = navigator.userAgent
  if (/Windows NT 10/i.test(ua)) return 'DESKTOP-LOCAL'
  if (/Windows/i.test(ua)) return 'WIN-PC'
  if (/Mac OS X|Macintosh/i.test(ua)) return 'MacBook'
  if (/iPhone/i.test(ua)) return 'iPhone'
  if (/iPad/i.test(ua)) return 'iPad'
  if (/Android/i.test(ua)) return 'Android'
  return 'This device'
}

function readAliases(): Record<string, string> {
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY)
    return raw ? JSON.parse(raw) as Record<string, string> : {}
  } catch { return {} }
}

const deviceIcon: Record<DeviceType, 'phone' | 'laptop' | 'desktop' | 'tablet' | 'shield'> = {
  phone: 'phone', laptop: 'laptop', desktop: 'desktop', tablet: 'tablet', local: 'shield',
}

export function useDevices(items: Ref<HistoryItem[]>, localFallbackName: Ref<string>) {
  const aliases = ref<Record<string, string>>(readAliases())
  watch(aliases, value => { try { window.localStorage.setItem(STORAGE_KEY, JSON.stringify(value)) } catch { /* optional */ } }, { deep: true })

  const local: DeviceView = {
    id: 'local', name: localFallbackName.value, type: PLATFORM, tint: 0,
    systemName: detectSystemName(), isLocal: true,
  }
  const current = computed<DeviceView>(() => ({ ...local, name: aliases.value['local'] || localFallbackName.value }))

  const fromHistory = computed<DeviceView[]>(() => {
    const seen = new Map<string, DeviceView>()
    for (const item of items.value) {
      const src: SourceDevice | undefined = item.sourceDevice
      if (!src || src.id === 'local' || seen.has(src.id)) continue
      seen.set(src.id, {
        id: src.id, type: src.type, tint: src.tint ?? 0,
        systemName: src.name, name: aliases.value[src.id] || src.name, isLocal: false,
      })
    }
    return [...seen.values()]
  })

  function getDevice(item: HistoryItem | null | undefined): DeviceView {
    const src = item?.sourceDevice
    if (!src || src.id === 'local') return current.value
    return {
      id: src.id, type: src.type, tint: src.tint ?? 0,
      systemName: src.name, name: aliases.value[src.id] || src.name, isLocal: false,
    }
  }

  function rename(id: string, alias: string) {
    const next = { ...aliases.value }
    const trimmed = alias.trim()
    if (!trimmed) delete next[id]
    else next[id] = trimmed
    aliases.value = next
  }
  function restore(id: string) {
    const next = { ...aliases.value }
    delete next[id]
    aliases.value = next
  }
  function aliasOf(id: string): string { return aliases.value[id] ?? '' }
  const deviceIconOf = (type: DeviceType) => deviceIcon[type]

  return { current, fromHistory, getDevice, rename, restore, aliasOf, deviceIcon: deviceIconOf }
}

export type DeviceDirectory = ReturnType<typeof useDevices>
