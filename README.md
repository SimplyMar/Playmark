# Playmark

Pick a game, preview your Discord activity, and share it from Windows. When you open a game Playmark recognizes, it steps aside so Discord can show the game's own activity.

**[Download for Windows x64](https://github.com/SimplyMar/Playmark/releases/latest)** · [First run](#first-run) · [Discord Quests](#playing-for-a-discord-quest) · [Privacy](docs/PRIVACY.md) · [Build from source](#build-from-source)

![Playmark showing a game preview with online artwork enabled](docs/catalog.png)

Logos and covers load automatically when available. Search stays on your PC unless you turn on Steam search. The catalog still works offline. Closing the window quits Playmark. There's no tray app, startup task, or Playmark account.

## First run

1. Download the **installer** or unzip the **portable** build and run `Playmark.exe`. Both use Microsoft's [WebView2 Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/). The builds are unsigned. You can compare the download with `SHA256SUMS.txt` on the release page.
2. Open the **Discord desktop app** and sign in. Review [Activity Sharing](https://support.discord.com/hc/en-us/articles/7931156448919-Activity-Sharing-on-Discord-FAQ) before you share.
3. For manual sharing, open the [Discord Developer Portal](https://discord.com/developers/applications), choose **New Application**, and give it a name you're happy for others to see. Copy its **Application ID** from **General Information**.
4. Click the gear in Playmark, paste the ID into **Discord Application ID**, and click **Save**. One ID works across your catalog. Leave the field alone if you've already set it up.

You can browse and detect running games without an ID. Playmark never needs your Discord password, a token, or a client secret.

## Share a title

Press **Ctrl + K** and try `cod black ops 7`. Pick a result and check the preview on the right. If the catalog misses a title, type its full name and choose **Use “…”** below the results. Press **Esc** to clear the search.

![Local search with artwork turned off](docs/search.png)

- **Show on Discord** starts a manual activity and a fresh timer. It doesn't launch the game.
- **Switch game on Discord** replaces the previous title and resets the timer.
- **Stop** clears the manual activity. Minimizing keeps it running. Closing the window clears it and exits.
- Click a **star** to save a favorite. **Recent** keeps up to 40 shared titles on this PC. **Clear history** removes that local list.

Discord controls the final layout. It may use your registered application name as the heading, put the title in the details, or leave out an image.

## Playing for a Discord Quest?

Keep **Give running games priority** on. Accept the Quest in Discord, read its requirements, then launch the game normally. When Playmark recognizes it, **Game detected** shows the title and time since detection. Playmark stops its own manual activity and leaves Discord to handle the game. Manual sharing stays off when you finish.

Use the timer as a session clock. **Check the Quest in Discord for actual progress.** Playmark can't read your Quest progress, complete objectives, or claim rewards. Sharing a title manually doesn't count as playing the game. See the [Discord Quests FAQ](https://support.discord.com/hc/en-us/articles/22225719947543-Discord-Quests-FAQ) for eligibility and tracking.

## Choose what goes online

Open the gear in the upper-right corner. You can load artwork and keep your search text local. To browse without requesting any images or Steam results, switch both options off and click **Save**.

| Action | What happens |
| --- | --- |
| Search with the default settings | Playmark searches the bundled catalog on your PC. |
| Share an activity | The Discord desktop app receives the title, start time and optional artwork. Your Discord settings control visibility. |
| **Load game logos and covers** (on by default) | Discord and Steam serve images. Steam receives game IDs to look up covers. |
| **Search Steam** (off by default) | Steam receives catalog searches of two or more characters. |
| Click **Update catalog** | Playmark downloads a new copy of the public catalog from Discord. |

Playmark has no analytics or developer server. Your process list, Discord account details, favorites and history aren't sent to the developer. [Read the data flow and storage details](docs/PRIVACY.md).

## Troubleshooting

**The share button is disabled.** Look for a game under **Game detected**. Close that game or turn off **Give running games priority** in Settings. This only changes Playmark's behavior.

**Discord is open but my friends can't see the activity.** The indicator only checks whether the desktop app is running. Check your Application ID, Activity Sharing, and server settings. If Discord restarted, click **Show on Discord** again.

**A game is missing or misidentified.** Try **Update catalog**. Some launchers and shared executable names are skipped to avoid false matches. You can still use a custom title. [Report a mismatch](https://github.com/SimplyMar/Playmark/issues) with the game name and steps to reproduce. Leave out account details and private paths.

**There are no pictures.** Check your connection and **Settings → Load game logos and covers**. Upgrading from 1.1.0 keeps any saved online preference until you change it. Some games don't have artwork.

## Build from source

Use Windows x64 with Node.js and npm, stable Rust for MSVC, the Microsoft C++ build tools, and WebView2. See [Tauri's Windows prerequisites](https://v2.tauri.app/start/prerequisites/).

```powershell
git clone https://github.com/SimplyMar/Playmark.git
cd Playmark
npm ci
npm test
npm run tauri build
```

Run `npm run tauri dev` for development. The portable executable is in `src-tauri/target/release/` and the installer is in `src-tauri/target/release/bundle/nsis/`. The default tests use a simulated Discord connection. The ignored live tests can contact Steam or change a real Discord activity. Run only the specific test you intend to use.

The bundled snapshot comes from [Discord's detectable applications](https://discord.com/api/v10/applications/detectable). To refresh it for a build, run `npm run snapshot` and review the changes. The catalog can include other apps and titles in their original languages.

Playmark is an independent project. Discord, Steam, game names and artwork belong to their respective owners.
