import type { PluginMeta, PluginOutput } from "@/lib/plugin-types"
import type { DisplayMode, PluginSettings } from "@/lib/settings"
import { getEnabledPluginIds } from "@/lib/settings"
import { formatResetRelativeLabel } from "@/lib/reset-tooltip"
import { clamp01 } from "@/lib/utils"

type PluginState = {
  data: PluginOutput | null
  loading: boolean
  error: string | null
}

// Sent to Rust `set_tray_usage_items` (camelCase, Tauri converts).
export type TrayUsageItem = {
  pluginId: string
  text: string
}

type ProgressLine = Extract<PluginOutput["lines"][number], { type: "progress" }>

function isProgressLine(line: PluginOutput["lines"][number]): line is ProgressLine {
  return line.type === "progress"
}

/**
 * Rows for the tray menu: every enabled provider with its overview limits,
 * e.g. "Claude · Session: 58% left · Resets in 2h 10m".
 */
export function buildTrayUsageItems(args: {
  pluginsMeta: PluginMeta[]
  pluginSettings: PluginSettings | null
  pluginStates: Record<string, PluginState | undefined>
  displayMode: DisplayMode
  nowMs: number
}): TrayUsageItem[] {
  const { pluginsMeta, pluginSettings, pluginStates, displayMode, nowMs } = args
  if (!pluginSettings) return []

  const metaById = new Map(pluginsMeta.map((p) => [p.id, p]))
  const items: TrayUsageItem[] = []

  for (const id of getEnabledPluginIds(pluginSettings)) {
    const meta = metaById.get(id)
    if (!meta) continue
    const star = pluginSettings.trayPinned === id ? "★ " : ""
    const name = `${star}${meta.name}`
    const state = pluginStates[id]

    if (state?.error && !state.data) {
      items.push({ pluginId: id, text: `${name}: error` })
      continue
    }
    if (!state?.data) {
      items.push({ pluginId: id, text: `${name}: loading…` })
      continue
    }

    // Only lines the plugin shows on the overview; keeps the menu short.
    const overviewLabels = new Set(
      meta.lines.filter((l) => l.type === "progress" && l.scope === "overview").map((l) => l.label)
    )
    const lines = state.data.lines
      .filter(isProgressLine)
      .filter((line) => overviewLabels.size === 0 || overviewLabels.has(line.label))
      .filter((line) => line.limit > 0)

    if (lines.length === 0) {
      items.push({ pluginId: id, text: `${name}: no limits` })
      continue
    }

    for (const line of lines) {
      const shown = displayMode === "used" ? line.used : line.limit - line.used
      const percent = Math.round(clamp01(shown / line.limit) * 100)
      const parts = [`${name} · ${line.label}: ${percent}% ${displayMode}`]
      const reset = line.resetsAt ? formatResetRelativeLabel(nowMs, line.resetsAt) : null
      if (reset) parts.push(reset)
      items.push({ pluginId: id, text: parts.join(" · ") })
    }
  }

  return items
}

export function areTrayUsageItemsEqual(a: TrayUsageItem[], b: TrayUsageItem[]): boolean {
  if (a.length !== b.length) return false
  return a.every((item, i) => item.pluginId === b[i]?.pluginId && item.text === b[i]?.text)
}
