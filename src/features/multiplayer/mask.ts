// Streamer mode (docs/MULTIPLAYER.md "Privacy and streamer mode"): addresses and folders shown by
// the Multiplayer tab are replaced by "•••" on screen. Copy address still copies the real value.

/** What a hidden address or folder shows as. */
export const HIDDEN = "•••"

// A Windows folder: a drive, an environment variable, a <game>/<build> placeholder or a share,
// then its parts. A part may hold spaces when another part follows it ("C:\Program Files\x").
const WIN_PART = String.raw`[^\\\s"<>|*?]+`
const WIN = String.raw`(?:[A-Za-z]:|%[A-Za-z_][\w]*%|<[a-z]+>|\\\\[^\\\s]+)\\(?:${WIN_PART}(?: ${WIN_PART})*\\)*(?:${WIN_PART})?`
// A Unix folder: ~/ or $HOME/, or an absolute path of two parts or more (not inside a URL).
const UNIX = String.raw`(?:~|\$HOME)/[^\s"<>|]*|(?<![\w.:/~-])/[\w.-]+(?:/[^\s"<>|/]+)+/?`
// IPv6 in brackets with an optional port, or bare (checked further in the replacer).
const IPV6_BRACKETS = String.raw`\[[0-9A-Fa-f:.%]*:[0-9A-Fa-f:.%]*\](?::\d{1,5})?`
const IPV6 = String.raw`(?<![\w:.])[0-9A-Fa-f]{0,4}(?::[0-9A-Fa-f]{0,4}){2,7}(?![\w:])`
const IPV4 = String.raw`(?<![\w.])(?:\d{1,3}\.){3}\d{1,3}(?::\d{1,5})?(?![\w.]*\d)`
// A host name with a port: play.example.com:30120, localhost:7788.
const HOST_PORT = String.raw`(?<![\w.-])(?:(?:[A-Za-z0-9-]+\.)+[A-Za-z]{2,}|localhost):\d{1,5}(?!\d)`

const PATTERN = new RegExp([IPV6_BRACKETS, WIN, UNIX, IPV4, HOST_PORT, IPV6].map((p) => `(${p})`).join("|"), "g")

/** A bare IPv6 address, not a clock time or a word: it has "::" or all eight groups, and a digit. */
function isIpv6(text: string): boolean {
  return (text.includes("::") || text.split(":").length === 8) && /[0-9A-Fa-f]/.test(text)
}

/**
 * The text with every IPv4 / IPv6 address, host:port and Windows or Unix folder in it replaced by
 * "•••" while streamer mode is on; the text as it is when it is off.
 */
export function hideIf(streamer: boolean, text: string): string
export function hideIf(streamer: boolean, text: string | null): string | null
export function hideIf(streamer: boolean, text: string | null): string | null {
  if (!streamer || !text) return text
  return text.replace(PATTERN, (match, _v6b, win, unix, _v4, _host, v6) => {
    if (v6 !== undefined && !isIpv6(match)) return match
    // A sentence's full stop or comma after a folder stays.
    if (win !== undefined || unix !== undefined) {
      const tail = /[.,;:)]+$/.exec(match)?.[0] ?? ""
      return HIDDEN + tail
    }
    return HIDDEN
  })
}

/** A value that is an address as a whole (a server's address), hidden in streamer mode. */
export function hideAddress(streamer: boolean, address: string): string {
  return streamer ? HIDDEN : address
}
