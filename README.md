# Playmark for Windows

Choose a title and start a session in a small Windows companion window. Minimize it to keep the timer going or close it to end the session. You no longer need a Discord Application ID.

**[Download for Windows x64](https://github.com/SimplyMar/Playmark/releases/latest)** · [First run](#first-run) · [Privacy](docs/PRIVACY.md) · [Build from source](#build-from-source)

![Playmark showing the session preview for Wuthering Waves](docs/catalog.png)

## First run

1. Quit older copies of Playmark, including any copy in the system tray. Install the Windows x64 build or extract the portable ZIP and open `Playmark.exe`. Both use [WebView2](https://developer.microsoft.com/en-us/microsoft-edge/webview2/) and .NET Framework 4.8. These builds are unsigned.
2. Open Discord desktop if you want to check activity. Review [Activity Sharing](https://support.discord.com/hc/en-us/articles/7931156448919-Activity-Sharing-on-Discord-FAQ) to choose who can see it.
3. Press **Ctrl + K** and search for a title. Pick a result and check **Session preview**. Selecting a game alone doesn't open a session.
4. Click **Start session**. Keep the companion open or minimized. Check Discord itself for the activity that others may see.

## What the controls do

- **Start session** opens Playmark's own companion under the filename in the preview. Wuthering Waves and Silver Palace are two supported examples. It never launches the actual game.
- **Start local timer** opens a generic Playmark window for a custom title or a game without a suitable filename. Neither the display name nor Steam search results alone establish a filename match.
- **Switch session** ends the previous window and starts a fresh timer. **Stop**, **End session**, or closing either window ends the session. Closing the main window also quits Playmark.
- **Give running games priority** is on by default. If Playmark detects a matching game process, it ends its own companion and pauses manual starts. You can change this in Settings.
- Click a star to save a title under **Favorites**. **Recent** keeps up to 40 titles on this PC. **Clear history** clears this local list.

## What Discord sees

Playmark no longer sends Rich Presence updates. Discord can independently detect running applications. The session clock measures only how long the companion has been open. A filename match, a running timer, or a status on your profile does not prove actual gameplay or Quest progress. To participate in a Quest, follow its requirements in Discord and check progress there. See the [Discord Quests FAQ](https://support.discord.com/hc/en-us/articles/22225719947543-Discord-Quests-FAQ).

## Privacy and troubleshooting

**No artwork?** Check your connection and **Load game logos and covers**. Images load from Discord and Steam when available. **Search Steam** is a separate option, off by default. Turn both off to browse offline. [See what stays on your PC](docs/PRIVACY.md).

**No session button?** Check whether a running game has priority. Some titles use shared launchers or require a specific installation path. For those games, a local timer may be the only option. Updating the catalog changes search and detection, but companion filenames are restricted to the catalog shipped in this build.

**Windows blocked the session?** Playmark needs permission to start its bundled companion in the app's local data folder. Check the Windows error and your organization's software policy. Leave security protections enabled.

## Build from source

Use Windows x64, Node.js and npm, stable Rust for MSVC, the Microsoft C++ build tools, WebView2 and the .NET Framework 4.x C# compiler. See [Tauri's Windows prerequisites](https://v2.tauri.app/start/prerequisites/).

```powershell
npm ci
npm test
npm run tauri build
```

Run `npm run tauri dev` for development. The build compiles `src-tauri/companion/Session.cs` once and embeds the result in Playmark. The portable executable is in `src-tauri/target/release/` and the installer is in `src-tauri/target/release/bundle/nsis/`. Default tests don't change Discord activity.

The bundled snapshot comes from [Discord's detectable applications](https://discord.com/api/v10/applications/detectable). To refresh it for a build, run `npm run snapshot` and review the changes. The catalog can include other apps and titles in their original languages.

Playmark is an independent project. Discord, Steam, game names and artwork belong to their respective owners.
