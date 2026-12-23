import { describe, expect, it } from "vitest"
import { avatarBase, avatarUrl } from "./avatar"

describe("avatarBase", () => {
  it("uses GitHub for a project with an owner", () => {
    expect(avatarBase({ repo: "DexNom/VIctory", owner: "DexNom" })).toBe("https://github.com/DexNom.png")
  })

  it("uses the site's own address for a clone link", () => {
    expect(avatarBase({ repo: "https://git.vodka.build/skuza/vodka", owner: null })).toBe("https://git.vodka.build/skuza.png")
    expect(avatarBase({ repo: "https://git.gtahub.st/recklessfish/CNF-Larp.git", owner: null })).toBe("https://git.gtahub.st/recklessfish.png")
  })

  it("gives nothing for imports, plain names and links with a login", () => {
    expect(avatarBase({ repo: "Some zip", owner: null })).toBeNull()
    expect(avatarBase({ repo: "https://user:pw@git.example/owner/name", owner: null })).toBeNull()
    expect(avatarBase({ repo: "https://git.example/", owner: null })).toBeNull()
  })

  it("uses the kept file for a project with an override, however its link is written", () => {
    for (const repo of ["https://git.gay/gta/absinth", "https://git.gay/gta/absinth.git", "https://GIT.gay/GTA/Absinth/"]) {
      expect(avatarBase({ repo, owner: null })).toBe("/icons/absinth.webp")
    }
    expect(avatarBase({ repo: "https://git.gay/gta/other", owner: null })).toBe("https://git.gay/gta.png")
  })
})

describe("avatarUrl", () => {
  it("asks a site for a size, and leaves a kept file alone", () => {
    expect(avatarUrl("https://github.com/x.png", 96)).toBe("https://github.com/x.png?size=96")
    expect(avatarUrl("/icons/absinth.webp", 96)).toBe("/icons/absinth.webp")
  })
})
