import { useEffect } from "react"
import { toast } from "sonner"
import { t } from "@/i18n"
import { allProjects, run, useAlias, useStore } from "@/lib/store"

/**
 * An installed game seen running that the launcher did not start (a game opened from its own
 * launcher, say): asks once whether to track it, so its frame rate and length are not lost.
 * Track starts the same session as the Track dialog; Not now is remembered for that process.
 * The launcher decides when to ask (src-tauri/src/launcher/detect.rs); this only shows it.
 */
export function useDetectedRun() {
  const detected = useStore((s) => s.snap?.detected_run ?? null)
  const alias = useAlias()
  const repo = detected?.repo
  const pid = detected?.pid
  useEffect(() => {
    if (repo == null || pid == null) return
    const snap = useStore.getState().snap
    const project = snap ? allProjects(snap).find((p) => p.repo === repo) : undefined
    const name = project ? alias(project).name : repo
    const id = `detected-run:${pid}`
    let answered = false
    toast(t("library.action.detectedRun", { name }), {
      id,
      duration: Infinity,
      action: {
        label: t("library.action.detectedTrack"),
        onClick: () => {
          answered = true
          void run({ type: "track", repo, pid })
        },
      },
      cancel: {
        label: t("library.action.detectedLater"),
        onClick: () => {
          answered = true
          void run({ type: "decline_detected_run", pid })
        },
      },
      // Closed any other way (swiped away): the same as Not now.
      onDismiss: () => {
        if (!answered) void run({ type: "decline_detected_run", pid })
      },
    })
    return () => {
      // Gone from the snapshot (the game closed, or a job began): no answer is sent for it.
      answered = true
      toast.dismiss(id)
    }
    // The name is read once: the toast is not drawn again when the list reloads.
  }, [repo, pid])
}
