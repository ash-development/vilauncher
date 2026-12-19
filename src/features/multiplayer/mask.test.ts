import { describe, expect, it } from "vitest"
import { HIDDEN, hideIf } from "./mask"

describe("hideIf", () => {
  it("leaves text as it is when streamer mode is off", () => {
    expect(hideIf(false, "The server answers at 203.0.113.24:30120.")).toBe("The server answers at 203.0.113.24:30120.")
    expect(hideIf(true, null)).toBeNull()
  })

  it("hides IPv4 addresses, with or without a port", () => {
    expect(hideIf(true, "The server answers at 203.0.113.24:30120.")).toBe(`The server answers at ${HIDDEN}.`)
    expect(hideIf(true, "Friends can reach you at 203.0.113.7 (your router keeps the port).")).toBe(`Friends can reach you at ${HIDDEN} (your router keeps the port).`)
  })

  it("hides IPv6 addresses in brackets and bare", () => {
    expect(hideIf(true, "Joining [2001:db8::1]:7788 now")).toBe(`Joining ${HIDDEN} now`)
    expect(hideIf(true, "Your address is 2001:db8:85a3::8a2e:370:7334")).toBe(`Your address is ${HIDDEN}`)
  })

  it("hides host names with a port", () => {
    expect(hideIf(true, "Asking play.example.com:30120 and localhost:7788")).toBe(`Asking ${HIDDEN} and ${HIDDEN}`)
  })

  it("hides Windows folders, spaces in them included", () => {
    expect(hideIf(true, "Could not write C:\\Program Files\\VILauncher\\logs\\mp.log: denied")).toBe(`Could not write ${HIDDEN}: denied`)
    expect(hideIf(true, "%LOCALAPPDATA%\\larp\\logs\\sixm-host.log")).toBe(HIDDEN)
    expect(hideIf(true, "Saved in <game>\\mods\\x\\profile.log.")).toBe(`Saved in ${HIDDEN}.`)
  })

  it("hides Unix folders", () => {
    expect(hideIf(true, "Log: /home/sam/.local/share/VILauncher/logs/mp.log")).toBe(`Log: ${HIDDEN}`)
    expect(hideIf(true, "In ~/Library/Logs/AmericasM, look there.")).toBe(`In ${HIDDEN}, look there.`)
  })

  it("leaves plain text alone", () => {
    const plain = [
      "UDP 30120 and TCP 30122",
      "GitHub is limiting downloads from your network until 18:40.",
      "Belobug runs FasterMP p11.214 and AmericasM 0.9.3.",
      "TCP/UDP and/or 1/2 of the players",
      "Open https://example.com/servers for the list.",
      "std::string",
    ]
    for (const text of plain) expect(hideIf(true, text)).toBe(text)
  })
})
