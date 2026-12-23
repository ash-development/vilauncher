import { FolderGit2, HardDrive, Package } from "lucide-react"
import { useEffect, useRef, useState } from "react"
import { avatarUrl } from "@/lib/avatar"
import type { Project } from "@/lib/types"
import { cn } from "@/lib/utils"

/** The project's face: its account's picture (GitHub, or Gitea/Forgejo hosts: src/lib/avatar.ts), or an icon for imports. `avatar` is `useAlias`'s, null in Screenshot mode. */
export function ProjectAvatar({ project, avatar, size = 28, className }: { project: Project; avatar: string | null; size?: number; className?: string }) {
  // A picture that fails (GitHub can refuse a burst of requests) gets one more try before the icon.
  const [tries, setTries] = useState(0)
  const failed = tries > 1
  const retry = useRef<ReturnType<typeof setTimeout> | undefined>(undefined)
  useEffect(() => () => clearTimeout(retry.current), [])
  const style = { width: size, height: size, borderRadius: size * 0.24 }
  if (avatar && !failed) {
    return (
      <img
        key={tries}
        src={avatarUrl(avatar, size > 48 ? 256 : size * 3)}
        alt=""
        style={style}
        draggable={false}
        loading="lazy"
        onError={() => {
          clearTimeout(retry.current)
          retry.current = setTimeout(() => setTries((n) => n + 1), tries === 0 ? 1500 : 0)
        }}
        className={cn("shrink-0 bg-fill-2 object-cover ring-1 ring-line ring-inset", className)}
      />
    )
  }
  const Icon = project.kind === "zip" ? Package : project.kind === "local" ? HardDrive : FolderGit2
  return (
    <span style={style} className={cn("grid shrink-0 place-items-center bg-fill-3 text-fg-2 ring-1 ring-line ring-inset", className)}>
      <Icon style={{ width: size * 0.5, height: size * 0.5 }} strokeWidth={1.75} />
    </span>
  )
}
