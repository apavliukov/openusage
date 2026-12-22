import { describe, expect, it } from "vitest"
import type { PluginMeta, PluginOutput } from "@/lib/plugin-types"
import { buildTrayUsageItems } from "@/lib/tray-menu-items"

const meta = (id: string, name: string): PluginMeta => ({
  id,
  name,
  iconUrl: "",
  primaryCandidates: ["Session"],
  lines: [
    { type: "progress", label: "Session", scope: "overview" },
    { type: "progress", label: "Weekly", scope: "overview" },
    { type: "progress", label: "Opus", scope: "detail" },
  ],
})

const output = (lines: PluginOutput["lines"]): PluginOutput =>
  ({ providerId: "x", displayName: "x", lines }) as PluginOutput

const now = Date.parse("2026-12-22T12:00:00Z")
const progress = (label: string, used: number, resetsAt?: string) => ({
  type: "progress" as const,
  label,
  used,
  limit: 100,
  format: { kind: "percent" as const },
  resetsAt,
})

describe("buildTrayUsageItems", () => {
  it("lists overview limits of every enabled provider, star on pinned", () => {
    const items = buildTrayUsageItems({
      pluginsMeta: [meta("claude", "Claude"), meta("codex", "Codex"), meta("cursor", "Cursor")],
      pluginSettings: { order: ["claude", "codex", "cursor"], disabled: ["cursor"], trayPinned: "codex" },
      pluginStates: {
        claude: {
          loading: false,
          error: null,
          data: output([
            progress("Session", 42, "2026-12-22T14:10:00Z"),
            progress("Weekly", 20),
            progress("Opus", 5),
          ]),
        },
        codex: { loading: true, error: null, data: null },
      },
      displayMode: "left",
      nowMs: now,
    })
    expect(items).toEqual([
      { pluginId: "claude", text: "Claude · Session: 58% left · Resets in 2h 10m" },
      { pluginId: "claude", text: "Claude · Weekly: 80% left" },
      { pluginId: "codex", text: "★ Codex: loading…" },
    ])
  })

  it("shows errors and respects used mode", () => {
    const items = buildTrayUsageItems({
      pluginsMeta: [meta("claude", "Claude"), meta("codex", "Codex")],
      pluginSettings: { order: ["claude", "codex"], disabled: [] },
      pluginStates: {
        claude: { loading: false, error: null, data: output([progress("Session", 42)]) },
        codex: { loading: false, error: "boom", data: null },
      },
      displayMode: "used",
      nowMs: now,
    })
    expect(items.map((i) => i.text)).toEqual(["Claude · Session: 42% used", "Codex: error"])
  })
})
