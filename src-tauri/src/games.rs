use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use windows_sys::Win32::{
    Foundation::*,
    System::{Diagnostics::ToolHelp::*, Threading::*},
};

#[derive(Clone, Serialize, Deserialize, Debug, Default)]
pub struct Game {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub steam: String,
    pub genre: String,
    #[serde(skip)]
    pub(crate) keys: String,
}
#[derive(Default)]
pub struct Catalog {
    pub all: Vec<Game>,
    rules: HashMap<String, Vec<(String, usize)>>,
}
pub fn norm(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}
fn field(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap_or("").to_owned()
}
fn items<'a>(v: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    v[key].as_array().into_iter().flatten()
}
fn numeric(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|n| n.is_ascii_digit())
}
pub(crate) fn valid_stem(s: &str) -> bool {
    if s.is_empty()
        || s.len() > 90
        || s.trim() != s
        || !s
            .chars()
            .all(|ch| ch.is_alphanumeric() || " -_()'".contains(ch))
    {
        return false;
    }
    let key = s.to_ascii_lowercase();
    let device = key
        .strip_prefix("com")
        .or_else(|| key.strip_prefix("lpt"))
        .is_some_and(|n| {
            matches!(
                n,
                "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        });
    !device
        && !matches!(
            key.as_str(),
            "con"
                | "aux"
                | "prn"
                | "nul"
                | "clock"
                | "explorer"
                | "cmd"
                | "powershell"
                | "pwsh"
                | "taskmgr"
                | "svchost"
                | "lsass"
                | "winlogon"
                | "wininit"
                | "rundll32"
                | "msiexec"
                | "playmark"
                | "playmark session"
                | "discord"
                | "steam"
        )
        && !["setup", "update", "install", "patch"]
            .iter()
            .any(|word| key.contains(word))
}
impl Catalog {
    pub fn title_file(&self, game: &Game) -> Option<String> {
        let title = game.name.as_str();
        if !valid_stem(title) {
            return None;
        }
        for stem in [title.to_owned(), title.replace(' ', "")] {
            if !valid_stem(&stem) {
                continue;
            }
            let file = format!("{stem}.exe");
            let key = file.to_lowercase();
            if let Some(i) = self.identify(&key, 0) {
                let found = &self.all[i];
                if found.id == game.id && found.name == title {
                    return Some(file);
                }
            }
        }
        None
    }

    pub fn parse(data: &[u8]) -> Result<Self, String> {
        let raw: Vec<Value> =
            serde_json::from_slice(data).map_err(|_| "Could not read this catalog.")?;
        let mut db = Self::default();
        for v in raw {
            let id = field(&v, "id");
            let name = field(&v, "name");
            if !numeric(&id) || name.trim().is_empty() {
                continue;
            }
            let steam = items(&v, "third_party_skus")
                .find(|x| x["distributor"] == "steam")
                .map(|x| field(x, "id"))
                .filter(|s| numeric(s))
                .unwrap_or_default();
            let genre = items(&v, "themes")
                .filter_map(Value::as_str)
                .take(2)
                .collect::<Vec<_>>()
                .join(", ");
            let hash = ["icon_hash", "cover_image_hash"]
                .into_iter()
                .map(|k| field(&v, k))
                .find(|s| s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit()));
            let icon = hash
                .map(|s| format!("https://cdn.discordapp.com/app-icons/{id}/{s}.png?size=256"))
                .unwrap_or_default();
            let mut keys = norm(&name);
            for a in items(&v, "aliases").filter_map(Value::as_str) {
                if a != name {
                    keys.push(' ');
                    keys.push_str(&norm(a))
                }
            }
            if keys.starts_with("callofduty") {
                keys.push_str(&format!(
                    " cod{}",
                    norm(&name).trim_start_matches("callofduty")
                ))
            }
            for e in items(&v, "executables") {
                if e["os"] != "win32" || e["is_launcher"] == true || !e["arguments"].is_null() {
                    continue;
                }
                let path = field(e, "name").replace('\\', "/").to_lowercase();
                let file = path.rsplit('/').next().unwrap_or("");
                if !file.ends_with(".exe")
                    || file.starts_with('>')
                    || matches!(
                        file,
                        "javaw.exe"
                            | "launcher.exe"
                            | "game.exe"
                            | "client.exe"
                            | "setup.exe"
                            | "start.exe"
                            | "update.exe"
                            | "electron.exe"
                            | "chrome.exe"
                            | "msedge.exe"
                            | "discord.exe"
                            | "steam.exe"
                            | "playmark.exe"
                    )
                {
                    continue;
                }
                if !genre.is_empty()
                    || !steam.is_empty()
                    || matches!(name.as_str(), "ROBLOX" | "Minecraft" | "VALORANT")
                {
                    db.rules
                        .entry(file.into())
                        .or_default()
                        .push((path, db.all.len()));
                }
            }
            db.all.push(Game {
                id,
                name,
                genre,
                steam,
                icon,
                keys,
            });
        }
        if db.all.is_empty() {
            return Err("The catalog is empty.".into());
        }
        Ok(db)
    }
    pub fn search(&self, q: &str, limit: usize) -> Vec<Game> {
        const PICKS: [&str; 16] = [
            "Wuthering Waves",
            "Silver Palace",
            "Marvel Rivals",
            "Terraria",
            "Call of Duty: Black Ops 7",
            "VALORANT",
            "Minecraft",
            "ELDEN RING",
            "Fortnite",
            "Hades",
            "Stardew Valley",
            "ROBLOX",
            "Cyberpunk 2077",
            "Hollow Knight",
            "Forza Horizon 5",
            "Dota 2",
        ];
        let k = norm(q);
        let mut list: Vec<_> = self.all.iter().filter(|g| g.keys.contains(&k)).collect();
        if k.is_empty() {
            list.sort_by_cached_key(|g| {
                (
                    PICKS.iter().position(|p| *p == g.name).unwrap_or(100),
                    g.name.to_lowercase(),
                )
            });
        } else {
            list.sort_by_cached_key(|g| {
                let title = norm(&g.name);
                let rank = if title == k {
                    0
                } else if g.keys.split(' ').any(|s| s == k) {
                    1
                } else if title.starts_with(&k) {
                    2
                } else if title.contains(&k) {
                    3
                } else {
                    4
                };
                (
                    rank,
                    usize::from(!PICKS.contains(&g.name.as_str())),
                    title.len(),
                    title,
                )
            });
        }
        list.into_iter().take(limit.min(500)).cloned().collect()
    }
    fn identify(&self, file: &str, pid: u32) -> Option<usize> {
        let rules = self.rules.get(file)?;
        let full = if pid != 0 && rules.iter().any(|(r, _)| r.contains('/')) {
            process_path(pid)
        } else {
            String::new()
        };
        let mut found = HashSet::new();
        for (rule, i) in rules {
            if rule == file || full.ends_with(&format!("/{rule}")) {
                found.insert(*i);
            }
        }
        if found.len() == 1 {
            found.into_iter().next()
        } else {
            None
        }
    }
    pub fn running(&self, detect_games: bool, companion_pid: Option<u32>) -> (bool, Vec<Game>) {
        let mut live = Vec::new();
        let mut discord = false;
        // Read executable names locally. Only inspect full paths for ambiguous directory rules.
        unsafe {
            let h = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if h == INVALID_HANDLE_VALUE {
                return (false, live);
            }
            let mut e = PROCESSENTRY32W::default();
            e.dwSize = std::mem::size_of_val(&e) as u32;
            let mut ok = Process32FirstW(h, &mut e);
            let mut seen = HashSet::new();
            while ok != 0 {
                let n = e
                    .szExeFile
                    .iter()
                    .position(|v| *v == 0)
                    .unwrap_or(e.szExeFile.len());
                let file = String::from_utf16_lossy(&e.szExeFile[..n]).to_lowercase();
                if matches!(
                    file.as_str(),
                    "discord.exe" | "discordcanary.exe" | "discordptb.exe"
                ) {
                    discord = true
                }
                if detect_games && companion_pid != Some(e.th32ProcessID) {
                    if let Some(i) = self.identify(&file, e.th32ProcessID) {
                        if seen.insert(i) {
                            live.push(self.all[i].clone())
                        }
                    }
                }
                ok = Process32NextW(h, &mut e)
            }
            CloseHandle(h);
        }
        (discord, live)
    }
}
fn process_path(pid: u32) -> String {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return String::new();
        }
        let mut buf = [0u16; 2048];
        let mut n = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut n);
        CloseHandle(h);
        if ok == 0 {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..n as usize])
            .to_lowercase()
            .replace('\\', "/")
    }
}
pub async fn steam_search(client: &reqwest::Client, q: &str) -> Result<Vec<Game>, String> {
    if q.trim().chars().count() < 2 || q.len() > 512 {
        return Ok(vec![]);
    }
    let body: Value = client
        .get("https://store.steampowered.com/api/storesearch/")
        .query(&[("term", q), ("cc", "us"), ("l", "english")])
        .send()
        .await
        .and_then(|x| x.error_for_status())
        .map_err(|_| "Steam did not respond.")?
        .json()
        .await
        .map_err(|_| "Could not read the Steam search results.")?;
    Ok(items(&body, "items")
        .filter(|v| v["type"] == "app")
        .filter_map(|v| {
            let steam = v["id"].as_u64()?.to_string();
            let name = field(v, "name");
            let icon = field(v, "tiny_image");
            Some(Game {
                id: format!("s{steam}"),
                name,
                icon,
                steam,
                ..Default::default()
            })
        })
        .collect())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn games_and_variants() {
        let c = Catalog::parse(include_bytes!("../catalog.json")).unwrap();
        for name in [
            "Wuthering Waves",
            "Silver Palace",
            "Marvel Rivals",
            "Terraria",
            "Call of Duty: Black Ops 7",
        ] {
            assert_eq!(c.search(name, 1)[0].name, name)
        }
        assert!(c
            .search("call of duty", 100)
            .iter()
            .any(|g| g.name.contains("Black Ops 7")));
        assert!(c
            .search("cod black ops 7", 10)
            .iter()
            .any(|g| g.name.contains("Black Ops 7")));
        assert_eq!(
            c.all[c.identify("terraria.exe", 0).unwrap()].name,
            "Terraria"
        );
        assert!(c.identify("javaw.exe", 0).is_none());
        println!("{} titles, {} rules", c.all.len(), c.rules.len());
    }
    #[tokio::test]
    #[ignore]
    async fn live_steam() {
        assert!(steam_search(&reqwest::Client::new(), "Terraria")
            .await
            .unwrap()
            .iter()
            .any(|g| g.steam == "105600"));
    }
}
