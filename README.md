# Playmark for Windows

Pick a title, preview its Windows process name and start a timed session. Playmark runs its own companion without installing or launching the game.

**[Download Playmark for Windows x64](https://github.com/SimplyMar/Playmark/releases/latest)** · [Release notes](CHANGELOG.md) · [Privacy](docs/PRIVACY.md) · [Build from source](#build-from-source)

![Playmark showing the game catalog and the process preview before a session starts](docs/catalog.png)

## Choose a download

| File | When to use it |
| --- | --- |
| **Windows-x64-Setup.exe** | Install Playmark or update an existing installation. |
| **Windows-x64-Portable.zip** | Extract the ZIP and open `Playmark.exe` without installing it. |
| **Catalog.csv** | Look up a title, its detection method and the reason for that choice. |
| **Source.zip** | Inspect or build the source at the release tag. |
| **SHA256SUMS.txt** | Compare the SHA-256 checksum for your download with the published value. |

The installer and portable app share settings, favorites and recent titles on the same Windows account. Both require WebView2 and .NET Framework 4.8. The Windows builds are unsigned.

## First run

1. Finish any active session and quit older copies of Playmark. Run the installer or open the extracted portable app.
2. Press **Ctrl + K** and search for a title. Pick a result and check **Windows process**. Selecting a game only changes the preview.
3. Click **Start**. To verify the filename and PID, open Task Manager and look under **Details**. The companion window can be minimized.
4. Select another title and click **Switch session** to end the old process and start a new one. **Stop**, **End session** or closing either window ends the session. Closing the main window also quits Playmark.

[Search preview](docs/search.png) · [Settings](docs/settings.png)

## Process names

| Catalog title | Windows filename |
| --- | --- |
| ARKNIGHTS: ENDFIELD | `endfield.exe` |
| Wuthering Waves | `Wuthering Waves.exe` |
| Silver Palace | `Silver Palace.exe` |
| Path of Exile 2 | `path of exile 2\pathofexile.exe` |
| Hollow Knight | `hollow_knight.exe` |
| ELDEN RING | `game\eldenring.exe` |

Use the catalog filter to choose **All games**, **Windows matches only** or **Manual registration**. Favorites and Recent are independent of this filter.

- **Catalog match** means Playmark found a Windows rule. When multiple games share a filename, the most specific matching folder wins. Equal matches stay manual. The preview flags folder-dependent rules, launcher names and game selectors that Discord may interpret differently.
- **Manual registration** means the snapshot has no usable Windows rule. Each such bundled entry has a distinct companion filename and a repeatable path. Unlisted and custom titles use `Playmark Session.exe` instead.
- All sessions run Playmark's companion. The Windows product name remains Playmark. No game is installed or launched. The timer measures the local session. Discord may detect this process independently. Playmark never sends Rich Presence updates.

### Registering a session manually

1. Start the session and keep the companion window open.
2. In Discord desktop, open **User Settings** and select **Registered Games**.
3. Choose **Add it!** and look for the selected title. Confirm only if you want to register the companion. Review activity privacy settings before sharing.

[Discord's guide](https://support.discord.com/hc/en-us/articles/22489665250327-Recently-Played-Games-on-Profiles) describes this option. It may show a custom activity. Detection, official game artwork and persistence are not guaranteed.

### Catalog coverage in 1.6

The bundled snapshot contains 25,804 entries. Local checks found 10,372 Windows matches and 15,432 manual entries. Of the latter, 15,331 have no Windows executable entry, 43 have ambiguous matches, 40 have unsuitable paths or helper names and 18 only have unsupported formats or an explicit launcher flag. These counts describe the catalog, not live Discord results.

## Settings and troubleshooting

- **Give running games priority** ends the companion and pauses manual starts when Playmark detects another game. This is on by default. Playmark skips the PID of its own companion.
- Click the star beside a title to save a favorite. **Recent** keeps up to 40 titles on this PC. **Clear history** clears the local list.
- **Load game logos and covers** is on by default. **Search Steam** is off by default. Turn both off to browse offline. **Update catalog** updates search and detection. Only entries included in the build can supply companion filenames.
- Windows needs to allow Playmark to run its companion in the app data folder. If a session fails to start, check the error and your organization's software policy. Leave security protections enabled.

## Build from source

Use Windows x64, Node.js and npm, stable Rust for MSVC, the Microsoft C++ build tools, WebView2 and the .NET Framework 4.x C# compiler. See [Tauri's Windows prerequisites](https://v2.tauri.app/start/prerequisites/).

```powershell
npm ci
npm test
$env:CARGO_ENCODED_RUSTFLAGS = @("--remap-path-prefix=$env:USERPROFILE=build", "--remap-path-prefix=$((Get-Location).Path)=playmark") -join [char]31
npm run tauri build
```

The build flags replace local profile and checkout paths in Rust diagnostics. Run `npm run tauri dev` for development. The build compiles `src-tauri/companion/Session.cs` once and embeds the result in Playmark. The portable executable is in `src-tauri/target/release/` and the installer is in `src-tauri/target/release/bundle/nsis/`. Default tests do not launch a session.

The bundled snapshot comes from [Discord's detectable applications](https://discord.com/api/v10/applications/detectable). To refresh it for a build, run `npm run snapshot` and review the changes. The catalog can include other apps and titles in their original languages.

Playmark is an independent project. Discord, Steam, game names and artwork belong to their respective owners.
