use crate::games::{Catalog, Game};
use std::{
    fs::OpenOptions,
    io::{self, Read, Write},
    os::windows::fs::OpenOptionsExt,
    path::Path,
    process::{Child, Command, Stdio},
    sync::{mpsc, OnceLock},
    thread,
    time::{Duration, Instant},
};

const COMPANION: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/Playmark.Session.exe"));
const LOCAL: &str = "Playmark Session.exe";

// Neither a downloaded catalog, custom text nor a WebView request can supply
// a path or executable. Only unambiguous game titles from this build qualify.
pub fn title_file(game: &Game) -> Option<String> {
    static BUNDLED: OnceLock<Catalog> = OnceLock::new();
    let catalog = BUNDLED.get_or_init(|| {
        Catalog::parse(include_bytes!("../catalog.json")).expect("bundled catalog")
    });
    catalog.title_file(game)
}

pub struct Session {
    child: Child,
    _folder: tempfile::TempDir,
    pub file: String,
}

impl Session {
    pub fn start(base: &Path, game: &Game) -> Result<Self, String> {
        let file = title_file(game).unwrap_or_else(|| LOCAL.to_string());
        Self::launch(base, &game.name, file)
            .map_err(|e| format!("Could not open the Playmark session window. {e}"))
    }

    fn launch(base: &Path, title: &str, file: String) -> io::Result<Self> {
        let folder = tempfile::Builder::new()
            .prefix("session-")
            .tempdir_in(base)?;
        let path = folder.path().join(&file);
        // Always create our own file. Never open or replace an existing executable.
        let mut output = OpenOptions::new()
            .create_new(true)
            .write(true)
            .share_mode(0)
            .open(&path)?;
        output.write_all(COMPANION)?;
        drop(output);
        let mut child = Command::new(&path)
            .current_dir(folder.path())
            .arg(title)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let mut stdout = child.stdout.take().unwrap();
        let mut session = Self {
            child,
            _folder: folder,
            file,
        };
        let (tx, rx) = mpsc::channel();
        thread::Builder::new()
            .name("window-ready".into())
            .spawn(move || {
                let mut ready = [0u8; 1];
                let _ = tx.send(stdout.read_exact(&mut ready).is_ok() && ready[0] == 1);
            })?;
        if rx.recv_timeout(Duration::from_secs(8)) != Ok(true) || !session.is_open() {
            return Err(io::Error::other(
                "The window did not start. Check Windows app permissions and .NET Framework 4.8.",
            ));
        }
        Ok(session)
    }
    pub fn pid(&self) -> u32 {
        self.child.id()
    }
    pub fn is_open(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }
    pub fn local_only(&self) -> bool {
        self.file == LOCAL
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        drop(self.child.stdin.take());
        let deadline = Instant::now() + Duration::from_millis(1500);
        while self.is_open() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(20));
        }
        if self.is_open() {
            // This handle belongs only to the child we created.
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ambiguous_or_path_dependent_titles_stay_local() {
        let c=Catalog::parse(br#"[
            {"id":"1","name":"Comet","themes":["Test"],"executables":[{"os":"win32","name":"comet.exe"}]},
            {"id":"2","name":"Shared","themes":["Test"],"executables":[{"os":"win32","name":"shared.exe"}]},
            {"id":"3","name":"Other","themes":["Test"],"executables":[{"os":"win32","name":"shared.exe"}]},
            {"id":"4","name":"Orbit","themes":["Test"],"executables":[{"os":"win32","name":"bin/orbit.exe"}]}
        ]"#).unwrap();
        assert_eq!(c.title_file(&c.all[0]).as_deref(), Some("Comet.exe"));
        assert!(c.title_file(&c.all[1]).is_none());
        assert!(c.title_file(&c.all[3]).is_none());
        let mut altered = c.all[0].clone();
        altered.name = "Custom".into();
        assert!(c.title_file(&altered).is_none());
    }

    #[test]
    fn examples_and_custom_titles() {
        let c = Catalog::parse(include_bytes!("../catalog.json")).unwrap();
        for name in ["Wuthering Waves", "Silver Palace", "Terraria"] {
            let mut g = c.search(name, 1).remove(0);
            assert_eq!(title_file(&g), Some(format!("{name}.exe")));
            g.id = "m:custom".into();
            assert!(title_file(&g).is_none());
        }
        for name in [
            "../example",
            r"C:\test",
            "con",
            "COM1",
            "a.exe",
            "a:b",
            "a\u{202e}exe",
        ] {
            assert!(!crate::games::valid_stem(name));
        }
    }
}
