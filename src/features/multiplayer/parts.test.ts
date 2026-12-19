import { beforeAll, describe, expect, it, vi } from "vitest"
import { setLocale, t } from "@/i18n"
import { mockMpInstall, mockMpServers, mockMultiplayer } from "@/dev/mock-multiplayer"
import { portsText, runtimeNames, statusLine, upText } from "./parts"

beforeAll(() => setLocale("en"))

const BUILDS = [
  { repo: "Belobug/VIctory-Belobug-AMD", name: "Belobug" },
  { repo: "avatarmanz/VIctory-7900XTX", name: "AvatarManz" },
]

describe("multiplayer words", () => {
  it("names runtimes and ports for players", () => {
    expect(runtimeNames(["cnf-larp", "vodka"])).toBe("larp and VODKA")
    expect(runtimeNames(["*"])).toBe("any build")
    expect(portsText([{ port: 30120, proto: "udp" }, { port: 30122, proto: "tcp" }])).toBe("UDP 30120 and TCP 30122")
    expect(upText(t, 754)).toBe("Running for 13 minutes")
    expect(upText(t, 3 * 3600)).toBe("Running for 3 hours")
  })

  it("says what a row is, what is installed, and why a job failed", () => {
    const v = mockMultiplayer("failed", "windows", BUILDS, "D:\\Games\\Scarlett", true)
    const line = (id: string) => statusLine(t, v, v.projects.find((p) => p.id === id)!)
    expect(line("vonsek.americasm").text).toBe("Multiplayer · v0.9.1 installed")
    expect(line("joeplenty.menyoo-dx12")).toMatchObject({ bad: true })
    expect(line("vi-mp.vi-mp").text).toBe("Multiplayer · Works with larp and VODKA")
  })
})

describe("mock multiplayer", () => {
  it("installs over time", () => {
    vi.useFakeTimers()
    const view = () => mockMultiplayer("installed", "windows", BUILDS, "D:\\Games\\Scarlett", true)
    const project = (id: string) => view().projects.find((p) => p.id === id)!
    // FasterMP is for both builds; AmericasM's server is Windows and Linux, Menyoo's Linux only.
    expect(project("traidy2222.fastermp").builds.map((b) => b.name)).toEqual(["Belobug", "AvatarManz"])
    expect(project("joeplenty.menyoo-dx12").server).toBeNull()
    mockMpInstall("vonsek.americasm")
    expect(project("vonsek.americasm").job).toMatchObject({ state: "working", what: "update" })
    vi.advanceTimersByTime(3000)
    expect(project("vonsek.americasm")).toMatchObject({ job: { state: "idle" }, installed: "v0.9.3", update: false })
    // No catalog project is a Keystone client now.
    expect(view().projects.some((p) => p.how === "keystone")).toBe(false)
    vi.useRealTimers()
  })
})

describe("mock server browser", () => {
  it("lists servers without VI-MP's failed list, with join links only where the project has them", () => {
    const s = mockMpServers("installed", "windows", BUILDS, false)
    expect(s.lists.find((l) => l.project === "vi-mp.vi-mp")?.ok).toBe(false)
    expect(s.servers.some((x) => x.project === "vi-mp.vi-mp")).toBe(false)
    expect(s.servers.filter((x) => x.join_link).every((x) => x.project === "vonsek.americasm")).toBe(true)
    expect(s.servers.every((x) => x.address.startsWith("203.0.113."))).toBe(true)
  })
})

describe("mock privacy", () => {
  it("allows and protects an item again, and refuses items without a switch", async () => {
    const { mockMpPrivacyAllow, mockMpName } = await import("@/dev/mock-multiplayer")
    const item = (id: string, what: string) => mockMultiplayer("installed", "windows", BUILDS, "D:\\Games\\Scarlett", true).projects.find((p) => p.id === id)!.privacy.find((i) => i.what === what)!
    expect(item("vonsek.americasm", "steam-presence")).toMatchObject({ can_allow: true, allowed: false })
    mockMpPrivacyAllow("vonsek.americasm", "steam-presence", true)
    expect(item("vonsek.americasm", "steam-presence").allowed).toBe(true)
    mockMpPrivacyAllow("vonsek.americasm", "steam-presence", false)
    expect(item("vonsek.americasm", "steam-presence").allowed).toBe(false)
    expect(() => mockMpPrivacyAllow("traidy2222.fastermp", "self-update", true)).toThrow()
    expect(() => mockMpName("desktop-1234")).toThrow()
    mockMpName("")
  })
})
