import { describe, expect, it, vi } from "vitest"
import { getTrayForegroundColor } from "@/hooks/app/use-tray-icon"

describe("getTrayForegroundColor", () => {
  it("always uses white on Linux, even in light system theme", () => {
    const matchMedia = vi.fn().mockReturnValue({ matches: false })
    vi.stubGlobal("matchMedia", matchMedia)
    expect(getTrayForegroundColor("system", true)).toBe("white")
    expect(getTrayForegroundColor("light", true)).toBe("white")
    vi.unstubAllGlobals()
  })

  it("follows explicit theme elsewhere", () => {
    expect(getTrayForegroundColor("dark", false)).toBe("white")
    expect(getTrayForegroundColor("light", false)).toBe("black")
  })
})
