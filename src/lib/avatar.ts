import type { Project } from "@/lib/types"

/**
 * Pictures kept in `public/icons` for projects whose site won't hand its account picture to another
 * site (git.gay's bot filter answers an image request with a challenge page). Add a line and a file
 * to give a project a picture of your own. The key is the project's link without `https://`, `.git`
 * or capitals: `owner/name` for a GitHub project.
 */
const ICON_OVERRIDES: Record<string, string> = {
  "git.gay/gta/absinth": "/icons/absinth.webp",
}

function overrideKey(repo: string) {
  return repo.trim().replace(/^https?:\/\//i, "").replace(/\/+$/, "").replace(/\.git$/i, "").toLowerCase()
}

/**
 * Where a project's account picture lives, without a size: GitHub's `github.com/<owner>.png`, or for
 * a project on another site (its `repo` is then a clone link) `<host>/<owner>.png`, which Gitea,
 * Forgejo and Codeberg serve the same way. A project in `ICON_OVERRIDES` uses its own file instead.
 * None for imports and links that name no account.
 */
export function avatarBase(p: Pick<Project, "repo" | "owner">): string | null {
  const own = ICON_OVERRIDES[overrideKey(p.repo)]
  if (own) return own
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

/** The picture at `px` pixels (a file of our own has one size). */
export function avatarUrl(base: string, px: number) {
  return base.startsWith("/") ? base : `${base}?size=${px}`
}
