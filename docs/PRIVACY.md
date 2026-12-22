# Privacy in Playmark 1.1

Playmark has no account system, analytics endpoint, advertising SDK, or developer server. You can search the bundled game catalog with the network disconnected. Sharing an activity requires Discord.

## While the window is open

Every three seconds Playmark checks Windows process names to see whether Discord is running. With **Give running games priority** enabled, it also matches names against the local game catalog. Some matches require checking part of the executable path. The process list and paths stay on the PC. The timer starts when Playmark detects a game and resets when that game disappears. It doesn't read game memory or Quest progress.

Minimizing leaves the app running. **Stop** ends a manual activity. Closing the window or choosing **Quit** asks Discord to clear it, disconnects, and exits Playmark. There is no background service or automatic startup. If Discord is unreachable, clearing may take longer on its side.

## What leaves the PC

**Manual activity.** Playmark opens a local connection to the Discord desktop client with your public Application ID. It sends its own process ID, the chosen title, the start timestamp, and, if enabled and available, an artwork URL. Discord can share this activity with others under your [activity settings](https://support.discord.com/hc/en-us/articles/7931156448919-Activity-Sharing-on-Discord-FAQ). Don't put private information in a custom title.

**Discord replies.** The client can include account information in its connection response. Playmark checks whether the client is ready and discards that response. It doesn't save or forward your Discord profile. It doesn't request messages, friends, a password, or a user token.

**Load game logos and covers** is on by default. Image requests go to Discord and Steam. Steam receives game IDs for cover previews. These requests can reveal which games you browse. Turn this off to use initials instead. Stop an existing activity to remove an image already shared with Discord.

**Search Steam** is off by default. Turning it on sends catalog searches of two or more characters to Steam as you type, including text you might later use as a custom title. You can leave this off and still see artwork. If you saved a preference in 1.1.0, both switches inherit it until you change them.

**Catalog updates.** Clicking **Update catalog** requests the public list from Discord, even when online search is off. The request doesn't include your own game list or Application ID.

As with other web requests, the services you contact can see your IP address. Discord, Steam, Windows and the WebView2 runtime have their own data practices.

## What stays on the PC

| Data | Where it lives | How to remove it |
| --- | --- | --- |
| Application ID | `application-id.txt` in the app data folder | Stop sharing, empty the field in Settings and save. |
| Detection preference | `auto.txt` | Change **Give running games priority** in Settings. |
| Downloaded catalog | `catalog.json` | Close Playmark and remove this file to use the bundled copy. |
| Favorites, up to 40 recent titles and online preferences | WebView2 local storage | Unstar titles, use **Recent → Clear history**, or change artwork and Steam search in Settings. |

The app data folder is `%LOCALAPPDATA%\id.playmark.desktop`. The portable build also uses local app data. WebView2 can cache images. Clearing Recent doesn't clear Discord's own history.

## Inspect the code

- [Process matching](../src-tauri/src/games.rs)
- [Window close, settings and network requests](../src-tauri/src/app.rs)
- [Discord connection and activity fields](../src-tauri/src/rpc.rs)
- [Local storage and the online search switch](../src/main.tsx)
