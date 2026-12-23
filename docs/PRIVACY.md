# Privacy in Playmark 1.6

Playmark has no account system, analytics endpoint, advertising SDK, or developer server. You can search the bundled game catalog with the network disconnected.

## While the window is open

Every three seconds Playmark checks Windows process names to see whether Discord is running. With **Give running games priority** enabled, it also matches names against the local game catalog. Some matches require checking part of the executable path. The process list and paths stay on the PC. The timer starts when Playmark detects a game and resets when that game disappears. It doesn't read game memory or Quest progress.

**Session window.** Clicking Start or Switch session creates a separate Playmark companion in a temporary folder under the app data folder. A catalog match may include subfolders inside this directory. The process name, relative path and Windows file description can identify the title. Manual sessions for bundled games use distinct filenames and a repeatable folder based on the public catalog ID. The folder is created fresh each time. If it already exists, Playmark leaves its contents untouched and uses a temporary path. Unlisted titles use the generic Playmark Session filename. The title also appears in the window and process arguments. Other apps on this PC may read it. Avoid personal information in custom titles.

**Stop**, closing the companion or quitting Playmark normally ends the session and removes its temporary folder. The companion also watches for the main app exiting unexpectedly. A crash or an antivirus lock may leave files behind. Playmark never replaces installed game files or starts a service.

## What leaves the PC

**Discord activity.** Playmark does not send Rich Presence updates or connect to the Discord desktop client. Discord may detect an executable independently and show it to other people according to your [activity settings](https://support.discord.com/hc/en-us/articles/7931156448919-Activity-Sharing-on-Discord-FAQ). Adding a running companion in Registered Games is optional and can create a saved Discord entry. Playmark does not change those settings. Closing a session ends the local process. Other apps may retain history.

**Load game logos and covers** is on by default. Image requests go to Discord and Steam. Steam receives game IDs for cover previews. These requests can reveal which games you browse. Turn this off to use initials instead.

**Search Steam** is off by default. Turning it on sends catalog searches of two or more characters to Steam as you type, including text you might later use as a custom title. You can leave this off and still see artwork. If you saved a preference in 1.1.0, both switches inherit it until you change them.

**Catalog updates.** Clicking **Update catalog** requests the public list from Discord, even when online search is off. The request doesn't include your own game list or Application ID.

As with other web requests, the services you contact can see your IP address. Discord, Steam, Windows and the WebView2 runtime have their own data practices.

## What stays on the PC

| Data | Where it lives | How to remove it |
| --- | --- | --- |
| Legacy Application ID | Older versions may have left an unused `application-id.txt` | You can remove the file after quitting older versions. |
| Detection preference | `auto.txt` | Change **Give running games priority** in Settings. |
| Downloaded catalog | `catalog.json` | Close Playmark and remove this file to use the bundled copy. |
| Favorites, up to 40 recent titles and online preferences | WebView2 local storage | Unstar titles, use **Recent → Clear history**, or change artwork and Steam search in Settings. |

The app data folder is `%LOCALAPPDATA%\id.playmark.desktop`. The portable build also uses local app data. WebView2 can cache images. Clearing Recent doesn't clear Discord's own history.

## Inspect the code

- [Windows file descriptions](../src-tauri/src/version_info.rs)
- [Session paths and registration](../src-tauri/src/plans.rs)
- [Process matching](../src-tauri/src/games.rs)
- [Window close, settings and network requests](../src-tauri/src/app.rs)
- [Window lifecycle](../src-tauri/src/session.rs) and [companion source](../src-tauri/companion/Session.cs)
- [Local storage and the online search switch](../src/main.tsx)
