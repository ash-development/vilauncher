import type { Project } from "@/lib/types"

/**
 * Where a project's account picture lives, without a size: GitHub's `github.com/<owner>.png`, or for
 * a project on another site (its `repo` is then a clone link) `<host>/<owner>.png`, which Gitea,
 * Forgejo and Codeberg serve the same way. None for imports and links that name no account.
 */
export function avatarBase(p: Pick<Project, "repo" | "owner">): string | null {
  if (p.owner) return `https://github.com/${encodeURIComponent(p.owner)}.png`
  if (!/^https?:\/\//i.test(p.repo)) return null
  try {
    const url = new URL(p.repo)
    const owner = url.pathname.split("/").filter(Boolean)[0]
    if (!owner || url.username || url.password) return null
    return `${url.origin}/${encodeURIComponent(owner)}.png`
  } catch {
    return null
  }
}

/** The picture at `px` pixels. */
export function avatarUrl(base: string, px: number) {
  return `${base}?size=${px}`
}
