import { useEffect, useState } from "react"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Group, Row } from "@/components/ui/group"
import { Input } from "@/components/ui/input"
import { Switch } from "@/components/ui/switch"
import { useT } from "@/i18n"
import { act } from "@/lib/api"
import { run } from "@/lib/store"
import type { MpNote, MpPrivacyItem, MpProject, MpView } from "@/lib/types"
import { clsx } from "clsx"

/**
 * Privacy for multiplayer (docs/MULTIPLAYER.md "Privacy and streamer mode"): the name other players
 * see, "What others can see" before the first public server, a project's privacy items, and
 * streamer mode's two switches (the Multiplayer page's foot and Settings).
 */

/** The error text of a refused action, without the "Error: " a thrown Error adds. */
function errorText(error: unknown): string {
  return error instanceof Error ? error.message : String(error)
}

/** The name dialog: one field, empty (the suggestion as its placeholder) while Join picks a random name; the launcher's refusal under it. */
export function NameDialog({ view: v, open, onOpenChange, ask }: { view: MpView; open: boolean; onOpenChange(open: boolean): void; ask(): void }) {
  const t = useT()
  const [name, setName] = useState("")
  const [error, setError] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)
  useEffect(() => {
    if (!open) return
    setName(v.privacy.name ?? "")
    setError(null)
    // Only when it opens: the view polls every second.
  }, [open])
  const save = () => {
    setBusy(true)
    act({ type: "mp_name", name: name.trim() })
      .then(() => {
        onOpenChange(false)
        ask()
      })
      .catch((e) => setError(errorText(e)))
      .finally(() => setBusy(false))
  }
  return (
    <Dialog
      open={open}
      onOpenChange={onOpenChange}
      title={t("multiplayer.privacy.nameTitle")}
      description={t("multiplayer.privacy.nameHint")}
      footer={
        <>
          <Button variant="primary" type="submit" form="mp-name" disabled={busy}>
            {t("common.save")}
          </Button>
          <Button variant="ghost" onClick={() => onOpenChange(false)}>
            {t("common.cancel")}
          </Button>
        </>
      }
    >
      <form
        id="mp-name"
        onSubmit={(e) => {
          e.preventDefault()
          save()
        }}
      >
        <Input
          value={name}
          placeholder={v.privacy.suggested}
          maxLength={24}
          aria-label={t("multiplayer.privacy.nameTitle")}
          aria-invalid={error !== null}
          aria-describedby={error ? "mp-name-error" : undefined}
          onChange={(e) => {
            setName(e.target.value)
            setError(null)
          }}
        />
        {error && (
          <p id="mp-name-error" role="alert" className="mt-2 text-caption text-bad">
            {error}
          </p>
        )}
      </form>
    </Dialog>
  )
}

/** "as <name>" on the setup line, or "as a random name" while there is none; opens the name dialog. */
export function NameButton({ view: v, ask }: { view: MpView; ask(): void }) {
  const t = useT()
  const [open, setOpen] = useState(false)
  const name = v.privacy.name
  return (
    <>
      <button
        type="button"
        onClick={() => setOpen(true)}
        className={clsx("max-w-48 shrink-0 cursor-pointer truncate text-secondary transition-colors hover:text-fg", name === null ? "text-fg-3" : "text-fg-2")}
      >
        {name === null ? t("multiplayer.privacy.asRandom") : t("multiplayer.privacy.as", { name })}
      </button>
      <NameDialog view={v} open={open} onOpenChange={setOpen} ask={ask} />
    </>
  )
}

type JoinTarget = { project: string; address: string | null; server_name: string | null }

/**
 * Join, with "What others can see" before the first public server. `join` starts it; `dialogs`
 * goes into the page. The name is optional: without one, each Join uses a new random name.
 */
export function useJoin(v: MpView, ask: () => void) {
  const [target, setTarget] = useState<JoinTarget | null>(null)
  const start = (j: JoinTarget) => void run({ type: "mp_join", project: j.project, address: j.address, server_name: j.server_name }).then(ask)
  const join = (j: JoinTarget) => {
    if (v.privacy.public_ack) start(j)
    else setTarget(j)
  }
  const project = target ? v.projects.find((p) => p.id === target.project) : undefined
  const dialogs = project && target && (
    <PublicDialog
      open
      project={project}
      name={v.privacy.name}
      onCancel={() => setTarget(null)}
      onJoin={() => {
        setTarget(null)
        void run({ type: "mp_public_ack" }).then(() => start(target))
      }}
    />
  )
  return { join, dialogs }
}

/** Peer-to-peer projects show the player's address to the other players too. */
function peerToPeer(p: MpProject): boolean {
  return p.privacy.some((i) => i.what === "address")
}

/** "What others can see": the name, the network address, the voice, and what the project itself keeps on. */
function PublicDialog({ open, project: p, name, onJoin, onCancel }: { open: boolean; project: MpProject; name: string | null; onJoin(): void; onCancel(): void }) {
  const t = useT()
  const stays = p.privacy.filter((i) => i.state === "on" && i.what !== "address")
  return (
    <Dialog
      open={open}
      onOpenChange={(o) => !o && onCancel()}
      title={t("multiplayer.privacy.publicTitle")}
      description={t("multiplayer.privacy.publicHint", { project: p.name })}
      footer={
        <>
          <Button variant="primary" onClick={onJoin}>
            {t("multiplayer.servers.join")}
          </Button>
          <Button variant="ghost" onClick={onCancel}>
            {t("common.cancel")}
          </Button>
        </>
      }
    >
      <div className="divide-y divide-line border-y border-line">
        <Line text={t("multiplayer.privacy.seeName")} side={name ?? t("multiplayer.privacy.randomName")} />
        <Line text={t(peerToPeer(p) ? "multiplayer.privacy.seeAddressPeers" : "multiplayer.privacy.seeAddress")} />
        <Line text={t("multiplayer.privacy.seeVoice")} />
        {stays.map((i) => (
          <Line key={`${i.what}-${i.line}`} text={i.line} side={t("multiplayer.privacy.states.on")} warn />
        ))}
      </div>
      <p className="mt-4 text-caption text-fg-3">{t("multiplayer.privacy.vpn")}</p>
    </Dialog>
  )
}

function Line({ text, side, warn }: { text: string; side?: string; warn?: boolean }) {
  return (
    <div className="flex min-h-11 items-center gap-4 py-2.5">
      <p className="min-w-0 flex-1 text-body text-fg">{text}</p>
      {side && <span className={clsx("shrink-0 text-secondary", warn ? "text-warn" : "text-fg-2")}>{side}</span>}
    </div>
  )
}

/** The event that opens a project's page at its Privacy group (the `review-privacy` fix). */
export const REVIEW_PRIVACY = "mp-review-privacy"

export function reviewPrivacy(project: string) {
  window.dispatchEvent(new CustomEvent<string>(REVIEW_PRIVACY, { detail: project }))
}

/** The id the page scrolls to for `review-privacy`. */
export const PRIVACY_ID = "mp-privacy"

/** What allowing an item means, worded per item. */
const ALLOW_WORDS = ["discord-presence", "steam-presence", "bug-upload", "crash-upload", "telemetry"] as const
type AllowWhat = (typeof ALLOW_WORDS)[number]
const worded = (what: MpPrivacyItem["what"]): what is AllowWhat => (ALLOW_WORDS as readonly string[]).includes(what)

/**
 * The project's privacy items as flat rows: the line, and what the launcher did as one quiet word.
 * An item the launcher turns off may be allowed again with its switch, after a confirm; off needs none.
 */
export function PrivacyGroup({ project: p, ask }: { project: MpProject; ask(): void }) {
  const t = useT()
  const [asking, setAsking] = useState<MpPrivacyItem | null>(null)
  if (p.privacy.length === 0) return null
  const allow = (what: MpPrivacyItem["what"], on: boolean) => void run({ type: "mp_privacy_allow", project: p.id, what, on }).then(ask)
  return (
    <div id={PRIVACY_ID} className="scroll-mt-6">
      <Group title={t("multiplayer.privacy.title")}>
        {p.privacy.map((i) => (
          <Row key={`${i.what}-${i.line}`} label={i.line}>
            <StateWord item={i} />
            {i.can_allow && (
              <Switch
                checked={i.allowed}
                onCheckedChange={(on) => (on ? setAsking(i) : allow(i.what, false))}
                aria-label={t("multiplayer.privacy.allowSwitch", { item: i.line })}
              />
            )}
          </Row>
        ))}
      </Group>
      <Dialog
        open={asking !== null}
        onOpenChange={(o) => !o && setAsking(null)}
        title={t("multiplayer.privacy.allowTitle", { project: p.name })}
        description={
          asking && (
            <>
              {worded(asking.what) ? t(`multiplayer.privacy.allow.${asking.what}`, { project: p.name }) : asking.line}{" "}
              {t("multiplayer.privacy.allowOnly", { project: p.name })}
            </>
          )
        }
        footer={
          <>
            <Button
              variant="primary"
              onClick={() => {
                if (asking) allow(asking.what, true)
                setAsking(null)
              }}
            >
              {t("multiplayer.privacy.allowButton")}
            </Button>
            <Button variant="ghost" onClick={() => setAsking(null)}>
              {t("common.cancel")}
            </Button>
          </>
        }
      />
    </div>
  )
}

function StateWord({ item }: { item: MpPrivacyItem }) {
  const t = useT()
  const warn = item.state === "on" || item.allowed
  return (
    <span className={clsx("text-secondary", warn ? "text-warn" : "text-fg-3")}>{item.allowed ? t("multiplayer.privacy.states.allowed") : t(`multiplayer.privacy.states.${item.state}`)}</span>
  )
}

/** The notes a privacy item of the project already says (the page shows them once, in Privacy). */
const NOTE_ITEMS: Partial<Record<MpNote, MpPrivacyItem["what"]>> = {
  "self-updates": "self-update",
  "steam-presence": "steam-presence",
  account: "account",
  "closed-relay": "relay",
}

export function privacyNotes(p: MpProject): Set<MpNote> {
  const whats = new Set(p.privacy.map((i) => i.what))
  return new Set((Object.keys(NOTE_ITEMS) as MpNote[]).filter((n) => whats.has(NOTE_ITEMS[n]!)))
}

/** A project whose page must be read before Install: notes, or something it keeps on. */
export function readBeforeInstall(p: MpProject): boolean {
  return p.notes.length > 0 || p.privacy.some((i) => i.state === "on")
}

/** "Streamer mode: on" in the Multiplayer page's foot, as a text toggle. */
export function StreamerToggle({ view: v, ask }: { view: MpView; ask(): void }) {
  const t = useT()
  const on = v.privacy.streamer
  return (
    <button type="button" aria-pressed={on} onClick={() => void run({ type: "mp_streamer", on: !on }).then(ask)} className="cursor-pointer transition-colors hover:text-fg-2">
      {t(on ? "multiplayer.privacy.streamerOn" : "multiplayer.privacy.streamerOff")}
    </button>
  )
}

/** Streamer mode's row in Settings; it reads the Multiplayer view for the saved state. */
export function StreamerRow() {
  const t = useT()
  const [on, setOn] = useState<boolean | null>(null)
  useEffect(() => {
    let live = true
    act<MpView>({ type: "mp" })
      .then((v) => live && setOn(v.privacy.streamer))
      .catch(() => {})
    return () => {
      live = false
    }
  }, [])
  return (
    <Row label={t("multiplayer.privacy.streamer")} hint={t("multiplayer.privacy.streamerHint")}>
      <Switch
        checked={on ?? false}
        disabled={on === null}
        onCheckedChange={(value) => {
          setOn(value)
          void run({ type: "mp_streamer", on: value })
        }}
        aria-label={t("multiplayer.privacy.streamer")}
      />
    </Row>
  )
}
