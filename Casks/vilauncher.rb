cask "vilauncher" do
  version "2.6.0"
  sha256 "9f5e1480f4320a742a88c6a2656029a586447b3240eb4a1352df4400bba43739"

  url "https://github.com/ash-development/vilauncher/releases/download/v#{version}/VILauncher_#{version}_universal.dmg"
  name "VILauncher"
  desc "Community launcher for VIctory-based game projects"
  homepage "https://github.com/ash-development/vilauncher"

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
