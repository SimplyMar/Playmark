//! Only the embedded catalog can specify process names or directories.
use crate::games::{norm, Catalog, Game};
use serde::Serialize;
use std::{
    collections::HashMap,
    io,
    path::{Path, PathBuf},
    sync::OnceLock,
};

#[derive(Clone, Debug, Serialize)]
pub struct Plan {
    relative: String,
    matched: bool,
    reason: &'static str,
    #[serde(skip)]
    registration_id: Option<String>,
}
impl Plan {
    pub fn folder(&self, base: &Path) -> io::Result<(tempfile::TempDir, bool)> {
        // A repeatable path lets a user register the same title again. Always
        // create a new directory, never trust leftovers after an interrupted run.
        if let Some(id) = &self.registration_id {
            if id.is_empty() || !id.bytes().all(|c| c.is_ascii_digit()) {
                return Err(io::Error::other("Invalid bundled title ID."));
            }
            match tempfile::Builder::new()
                .prefix(&format!("manual-{id}"))
                .rand_bytes(0)
                .tempdir_in(base)
            {
                Ok(folder) => return Ok((folder, false)),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => (),
                Err(e) => return Err(e),
            }
        }
        Ok((
            tempfile::Builder::new()
                .prefix("session-")
                .tempdir_in(base)?,
            self.registration_id.is_some(),
        ))
    }

    pub fn selector(&self) -> Option<&'static str> {
        if self.matched {
            Catalog::selector(self.filename())
        } else {
            None
        }
    }
    pub fn filename(&self) -> &str {
        self.relative.rsplit('/').next().unwrap()
    }
    pub fn create_path(&self, base: &Path) -> io::Result<PathBuf> {
        if !valid_path(&self.relative) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Invalid session path.",
            ));
        }
        let mut result = base.to_path_buf();
        let mut parts = self.relative.split('/').peekable();
        while let Some(part) = parts.next() {
            result.push(part);
            if parts.peek().is_some() {
                std::fs::create_dir(&result)?;
            }
        }
        Ok(result)
    }
}

fn component(s: &str) -> bool {
    if s.is_empty()
        || s.trim() != s
        || s.starts_with('.')
        || s.ends_with('.')
        || s.encode_utf16().count() > 112
        || !s
            .chars()
            .all(|c| c.is_alphanumeric() || " .-_()'!&,+~[];@’#{}$—".contains(c))
    {
        return false;
    }
    let key = s.split('.').next().unwrap().trim_end().to_ascii_lowercase();
    !matches!(
        key.as_str(),
        "con" | "aux" | "prn" | "nul" | "clock$" | "conin$" | "conout$"
    ) && !key
        .strip_prefix("com")
        .or_else(|| key.strip_prefix("lpt"))
        .is_some_and(|n| {
            matches!(
                n,
                "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
}
fn valid_path(path: &str) -> bool {
    let Some(stem) = path.strip_suffix(".exe") else {
        return false;
    };
    if path.encode_utf16().count() > 120
        || path.split('/').count() > 8
        || !path.split('/').all(component)
        || stem.ends_with('/')
        || stem.is_empty()
    {
        return false;
    }
    let file = stem.rsplit('/').next().unwrap().to_ascii_lowercase();
    if file == "playmark session" || file.starts_with("playmark - ") {
        return !stem.contains('/');
    }
    !matches!(
        file.as_str(),
        "explorer"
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
            | "discord"
            | "steam"
            | "chrome"
            | "msedge"
            | "electron"
            | "javaw"
            | "java"
            | "services"
            | "system"
            | "dwm"
            | "csrss"
            | "conhost"
            | "smss"
            | "winword"
            | "regedit"
            | "wscript"
            | "cscript"
            | "mshta"
            | "python"
            | "node"
            | "notepad"
            | "unins000"
    ) && !file.ends_with(".exe")
        && ![
            "setup",
            "update",
            "install",
            "patcher",
            "steamlauncher",
            "anticheat",
            "battleye",
            "gameguard",
            "crashreport",
            ".service",
        ]
        .iter()
        .any(|w| file.contains(w))
        && !file.ends_with("_be")
        && (!file.contains("patch") || file == "patch quest" || file.starts_with("dispatch-"))
        && (stem.contains('/') || !matches!(file.as_str(), "game" | "client" | "start" | "app"))
}

type Plans = HashMap<String, (String, Plan)>;
fn lookup(game: &Game) -> Option<&'static Plan> {
    static INDEX: OnceLock<Plans> = OnceLock::new();
    let index = INDEX.get_or_init(|| build(&Catalog::bundled_rules()));
    let (title, plan) = index.get(&game.id)?;
    (title == game.name.trim()).then_some(plan)
}
pub fn matched(game: &Game) -> bool {
    lookup(game).is_some_and(|plan| plan.matched)
}
pub fn resolve(game: &Game) -> Plan {
    lookup(game).cloned().unwrap_or_else(|| Plan {
        relative: "Playmark Session.exe".into(),
        matched: false,
        reason: "unlisted",
        registration_id: None,
    })
}

// Prefer recognizable title spellings, then conventional game folders
// and release builds. Always resolve ties deterministically.
fn score(title: &str, path: &str) -> (u8, bool, bool, bool, usize) {
    let (dir, file) = path.rsplit_once('/').unwrap_or(("", path));
    let stem = file.strip_suffix(".exe").unwrap();
    let title_key = norm(title);
    let rank = if stem.contains("launcher") {
        5
    } else if stem == title.to_lowercase() {
        0
    } else if norm(stem) == title_key {
        1
    } else if title
        .rsplit_once(':')
        .is_some_and(|(_, s)| norm(s) == norm(stem))
    {
        2
    } else {
        3
    };
    (
        rank,
        !dir.is_empty(),
        !dir.split('/').any(|p| norm(p) == title_key),
        !stem.ends_with("-shipping"),
        path.len(),
    )
}
fn local_name(g: &Game, c: &Catalog) -> String {
    let clean: String = g
        .name
        .chars()
        .map(|ch| {
            if ch.is_alphanumeric() || "-_()'".contains(ch) {
                ch
            } else {
                ' '
            }
        })
        .collect();
    let words = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut short = String::new();
    let mut units = 0;
    for ch in words.chars() {
        units += ch.len_utf16();
        if units > 72 {
            break;
        }
        short.push(ch);
    }
    let stem = short.trim_end();
    let candidate = format!("{stem}.exe");
    if valid_path(&candidate) && !c.rules.contains_key(&candidate.to_lowercase()) {
        return candidate;
    }
    if stem.is_empty() {
        format!("Playmark - {}.exe", g.id)
    } else {
        format!("Playmark - {stem}.exe")
    }
}
fn build(c: &Catalog) -> Plans {
    let mut reasons: Vec<_> = (0..c.all.len())
        .map(|i| {
            if c.windows_entries.contains(&i) {
                "format"
            } else {
                "missing"
            }
        })
        .collect();
    let mut subtype = vec!["matched"; c.all.len()];
    let mut best: Vec<Option<&str>> = vec![None; c.all.len()];
    for (file, rules) in &c.rules {
        for (path, i) in rules {
            if !valid_path(path) {
                if reasons[*i] != "shared" {
                    reasons[*i] = "restricted";
                }
                continue;
            }
            if Catalog::match_rules(rules, file, &format!("/{path}")) != Some(*i) {
                reasons[*i] = "shared";
                continue;
            }
            let title = &c.all[*i].name;
            let kind = if file.contains("launcher") {
                "launcher"
            } else if Catalog::selector(file).is_some() {
                "selector"
            } else if rules
                .iter()
                .any(|(other, j)| j != i && (other == file || path.ends_with(&format!("/{other}"))))
            {
                "folder"
            } else {
                "matched"
            };
            // Avoid replacing an unambiguous match with a weaker candidate.
            let rank = |k| match k {
                "matched" => 0,
                "folder" => 1,
                "selector" => 2,
                _ => 3,
            };
            if best[*i].is_none_or(|old| {
                (rank(kind), score(title, path), path.as_str())
                    < (rank(subtype[*i]), score(title, old), old)
            }) {
                best[*i] = Some(path);
                subtype[*i] = kind;
            }
        }
    }
    // Disambiguate local names that collide after truncation, punctuation
    // removal or case folding. Registration paths remain distinct as well.
    let mut local = HashMap::new();
    let mut counts = HashMap::new();
    for (i, g) in c.all.iter().enumerate() {
        if best[i].is_none() {
            let name = local_name(g, c);
            *counts.entry(name.to_lowercase()).or_insert(0usize) += 1;
            local.insert(i, name);
        }
    }
    c.all
        .iter()
        .enumerate()
        .map(|(i, g)| {
            let relative = match best[i] {
                Some(path) if path == format!("{}.exe", g.name.to_lowercase()) => {
                    format!("{}.exe", g.name)
                }
                Some(path) => path.into(),
                None => {
                    let name = local.remove(&i).unwrap();
                    if counts[&name.to_lowercase()] > 1 {
                        let stem = name.strip_suffix(".exe").unwrap();
                        format!("{stem} ({}).exe", g.id)
                    } else {
                        name
                    }
                }
            };
            (
                g.id.clone(),
                (
                    g.name.clone(),
                    Plan {
                        relative,
                        matched: best[i].is_some(),
                        reason: if best[i].is_some() {
                            subtype[i]
                        } else {
                            reasons[i]
                        },
                        registration_id: best[i].is_none().then(|| g.id.clone()),
                    },
                ),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_title_has_a_safe_plan_and_matches_round_trip() {
        let c = Catalog::bundled_rules();
        let (mut direct, mut nested, mut local) = (0, 0, 0);
        let mut counts = HashMap::new();
        let mut manual = std::collections::HashSet::new();
        let mut report = Vec::new();
        for (i, g) in c.all.iter().enumerate() {
            let p = resolve(g);
            *counts.entry(p.reason).or_insert(0usize) += 1;
            report.push(serde_json::json!([
                g.id, g.name, p.reason, p.relative, g.steam
            ]));
            if !p.matched {
                assert!(
                    manual.insert(p.relative.to_lowercase()),
                    "duplicate {}",
                    p.relative
                );
                assert_eq!(p.registration_id.as_ref(), Some(&g.id));
            }
            assert!(valid_path(&p.relative), "{g:?} {p:?}");
            assert_ne!(p.relative, "Playmark Session.exe", "{}", g.name);
            assert!(g.name.chars().count() <= 256 && !g.name.chars().any(char::is_control));
            let key = p.filename().to_lowercase();
            let found = c.rules.get(&key).and_then(|r| {
                Catalog::match_rules(
                    r,
                    &key,
                    &format!("c:/session/{}", p.relative.to_lowercase()),
                )
            });
            if p.matched {
                assert_eq!(found, Some(i), "{} {p:?}", g.name);
                if p.relative.contains('/') {
                    nested += 1;
                } else {
                    direct += 1;
                }
            } else {
                assert_eq!(found, None, "{} {p:?}", g.name);
                local += 1;
            }
        }
        println!(
            "{} titles: {direct} direct, {nested} nested, {local} local",
            c.all.len()
        );
        assert_eq!(direct + nested + local, c.all.len());
        println!("{counts:?}");
        if let Some(file) = std::env::var_os("PLAYMARK_COVERAGE_JSON") {
            std::fs::write(file, serde_json::to_vec(&report).unwrap()).unwrap();
        }
    }
    #[test]
    fn names_and_folders() {
        let c = Catalog::bundled_rules();
        for (q, expected) in [
            ("Broforce", "broforce_beta.exe"),
            ("Team Fortress 2", "hl2tf.exe"),
            ("Half-Life 2", "hl2hl2.exe"),
            ("Dispatch", "win64/dispatch-win64-shipping.exe"),
            ("Patch Quest", "patch quest/patch quest.exe"),
            ("Arknights Endfield", "endfield.exe"),
            ("Silver Palace", "Silver Palace.exe"),
            ("Wuthering Waves", "Wuthering Waves.exe"),
            ("Terraria", "Terraria.exe"),
            ("Hollow Knight", "hollow_knight.exe"),
            ("Counter-Strike 2", "win64/cs2.exe"),
            ("Path of Exile 2", "path of exile 2/pathofexile.exe"),
            ("ELDEN RING", "game/eldenring.exe"),
            ("Marvel Rivals", "win64/marvel-win64-shipping.exe"),
            ("Fortnite", "fortniteclient-win64-shipping.exe"),
            ("Honkai: Star Rail", "games/starrail.exe"),
        ] {
            let mut game = c.search(q, 1).remove(0);
            let p = resolve(&game);
            assert_eq!(p.relative, expected, "{q}");
            assert!(p.matched);
            let dir = tempfile::tempdir().unwrap();
            let path = p.create_path(dir.path()).unwrap();
            assert!(path.starts_with(dir.path()) && path.parent().unwrap().is_dir());
            game.name = "Arbitrary".into();
            assert_eq!(resolve(&game).relative, "Playmark Session.exe");
        }
        assert!(c.search_filtered("", 50, Some(true)).iter().all(matched));
        assert!(!matched(&c.search("Seasons after Fall", 1)[0]));
    }
    #[test]
    fn repeatable_manual_paths_and_collision_safety() {
        let c = Catalog::bundled_rules();
        let g = c.search("Seasons after Fall", 1).remove(0);
        let p = resolve(&g);
        assert_eq!(p.reason, "missing");
        let dir = tempfile::tempdir().unwrap();
        let (first, used_fallback) = p.folder(dir.path()).unwrap();
        assert!(!used_fallback);
        let path = p.create_path(first.path()).unwrap();
        std::fs::write(&path, b"user data").unwrap();
        let (other, used_fallback) = p.folder(dir.path()).unwrap();
        assert!(used_fallback);
        assert_ne!(first.path(), other.path());
        drop(other);
        assert_eq!(std::fs::read(&path).unwrap(), b"user data");
        drop(first);
        let (next, fallback) = p.folder(dir.path()).unwrap();
        assert!(!fallback);
        assert_eq!(p.create_path(next.path()).unwrap(), path);
        assert!(c
            .search_filtered("", 50, Some(false))
            .iter()
            .all(|g| !matched(g)));
        assert_eq!(
            resolve(&c.search("Team Fortress 2", 1)[0]).selector(),
            Some("tf")
        );
        assert_eq!(
            resolve(&c.search("Half-Life 2", 1)[0]).selector(),
            Some("hl2")
        );
    }
    #[test]
    fn prefer_specific_folders_but_do_not_guess_on_ties() {
        let mut rules = vec![
            ("shared.exe".to_owned(), 1),
            ("game/shared.exe".to_owned(), 2),
        ];
        assert_eq!(
            Catalog::match_rules(&rules, "shared.exe", "d:/game/shared.exe"),
            Some(2)
        );
        rules.reverse();
        assert_eq!(
            Catalog::match_rules(&rules, "shared.exe", "d:/game/shared.exe"),
            Some(2)
        );
        assert_eq!(
            Catalog::match_rules(&rules, "shared.exe", "d:/other/shared.exe"),
            Some(1)
        );
        rules.push(("game/shared.exe".to_owned(), 3));
        assert_eq!(
            Catalog::match_rules(&rules, "shared.exe", "d:/game/shared.exe"),
            None
        );
    }
    #[test]
    fn arbitrary_and_ambiguous_paths() {
        for bad in [
            "",
            "/a.exe",
            "../b.exe",
            r"c:\x.exe",
            "ab:cd.exe",
            "bad./x.exe",
            "a//x.exe",
            "x.exe.exe",
            "COM1/x.exe",
            "LPT².foo.exe",
            "nul.exe",
            "evil\u{202e}exe.exe",
            "win64/cmd.exe",
            "setup.exe",
            "./a.exe",
            "a/../../x.exe",
        ] {
            assert!(!valid_path(bad), "{bad}");
        }
        let c=Catalog::parse(br#"[{"id":"1","name":"A","themes":["Action"],"executables":[{"name":"shared.exe","os":"win32"}]},{"id":"2","name":"B","themes":["Action"],"executables":[{"name":"shared.exe","os":"win32"}]}]"#).unwrap();
        assert!(build(&c).values().all(|(_, p)| !p.matched));
        assert_eq!(
            resolve(&Game {
                id: "m:custom".into(),
                name: "cmd".into(),
                ..Default::default()
            })
            .relative,
            "Playmark Session.exe"
        );
    }
}
