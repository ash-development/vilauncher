# Discord Rich Presence: setup

Images in this folder (all 1024x1024):

| File | Upload as | Art asset name (exact) |
|---|---|---|
| `app-icon-1024.png` | App Icon (General Information) | n/a |
| `large-vilauncher.png` | Rich Presence > Art Assets | `vilauncher` |
| `small-playing.png` | Rich Presence > Art Assets | `playing` |
| `small-launcher.png` | Rich Presence > Art Assets | `launcher` |

The asset names are lowercase and must match exactly: the launcher sends them by name (`src-tauri/src/discord.rs`).

## In the Discord Developer Portal

1. Go to https://discord.com/developers/applications and press **New Application**.
2. Name it **VILauncher**. This name is what people see on your profile ("Playing VILauncher"). Accept the terms and press **Create**.
3. **General Information**: upload `app-icon-1024.png` as the App Icon, add a short description, then press **Copy** under **Application ID**. Keep this number.
4. **Rich Presence > Art Assets**: press **Add Image(s)** and upload the three art files. Name each one exactly as in the table above, then **Save Changes**. New assets can take a few minutes to show up in Discord.
5. You do not need OAuth2, a bot, or a redirect URL. Rich Presence over the local Discord app needs only the Application ID.

## In the launcher

1. Open `src-tauri/src/brand.rs` and paste the Application ID between the quotes of `DISCORD_APP_ID`.
2. Do not commit your own ID to the upstream repository unless its maintainers say to: it is meant to be their application's ID.
3. Run `pnpm tauri dev`. The Discord **desktop** app must be running (the website does not work).
4. In the launcher: Settings > General > **Show what I'm playing on Discord**. It is off by default and hidden until an ID is set.
5. If nothing shows, check Discord's own settings: User Settings > Activity Privacy (activity sharing must be on).

## What it shows

- In the launcher: "In the launcher", with the launcher badge.
- Playing a listed project: "Playing <name>", a "Build <version>" line (release tag, or the first 7 characters of a commit), an elapsed timer, and the play badge. A custom build shows "Playing a custom build" and no version, since it may be private.
