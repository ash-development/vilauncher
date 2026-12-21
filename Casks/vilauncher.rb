cask "vilauncher" do
  version "2.5.5"
  sha256 "728ba33f67f212123f7b2ee44ccd8313a3233586a86aef521a324053bd5e17d8"

  url "https://github.com/dazacode/vilauncher/releases/download/v#{version}/VILauncher_#{version}_universal.dmg"
  name "VILauncher"
  desc "Community launcher for VIctory-based game projects"
  homepage "https://github.com/dazacode/vilauncher"

  livecheck do
    url :url
    strategy :github_latest
  end

  auto_updates true
  depends_on macos: ">= :ventura"

  app "VILauncher.app"

  zap trash: [
    "~/Library/Application Support/VILauncher",
    "~/Library/Caches/com.viportlive.vilauncher",
    "~/Library/Saved Application State/com.viportlive.vilauncher.savedState",
    "~/Library/WebKit/com.viportlive.vilauncher",
  ]
end
