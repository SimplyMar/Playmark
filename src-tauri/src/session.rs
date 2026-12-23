use crate::{games::Game, plans};
use std::{
    fs::OpenOptions,
    io::{self, Read, Write},
    os::windows::fs::OpenOptionsExt,
    path::Path,
    process::{Child, Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

const COMPANION: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/Playmark.Session.exe"));

pub struct Session {
    child: Child,
    _folder: tempfile::TempDir,
    pub file: String,
    pub temporary_fallback: bool,
}

impl Session {
    pub fn start(base: &Path, game: &Game) -> Result<Self, String> {
        let plan = plans::resolve(game);
        Self::launch(base, &game.name, &plan)
            .map_err(|e| format!("Could not open the Playmark session window. {e}"))
    }

    fn launch(base: &Path, title: &str, plan: &plans::Plan) -> io::Result<Self> {
        let (folder, temporary_fallback) = plan.folder(base)?;
        // Each directory is new and private to this one session. Never use
        // existing folders, install locations or a path supplied by the UI.
        let path = plan.create_path(folder.path())?;
        let file = plan.filename().to_owned();
        // Always create our own file. Never open or replace an existing executable.
        let mut output = OpenOptions::new()
            .create_new(true)
            .write(true)
            .share_mode(0)
            .open(&path)?;
        output.write_all(COMPANION)?;
        drop(output);
        if file != "Playmark Session.exe" {
            crate::version_info::set_session_title(&path, title, &file)?;
        }
        let mut command = Command::new(&path);
        if let Some(key) = plan.selector() {
            command.args(["-game", key]);
        }
        let mut child = command
            .current_dir(path.parent().unwrap())
            .arg(title)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let mut stdout = child.stdout.take().unwrap();
        let mut session = Self {
            child,
            _folder: folder,
            temporary_fallback,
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
    fn session_resource_matches_the_selected_title() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("endfield.exe");
        std::fs::write(&path, COMPANION).unwrap();
        crate::version_info::set_session_title(&path, "ARKNIGHTS: ENDFIELD", "endfield.exe")
            .unwrap();
        let image = std::fs::read(path).unwrap();
        for text in ["ARKNIGHTS: ENDFIELD", "endfield.exe", "Playmark.Session"] {
            let encoded: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
            assert!(image.windows(encoded.len()).any(|bytes| bytes == encoded));
        }
    }
}
