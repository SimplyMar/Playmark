//! Windows reads FileDescription for the friendly process name in Task Manager.
//! Set it only on the new, private Playmark companion, keeping its product identity.
use std::{io, os::windows::ffi::OsStrExt, path::Path};
use windows_sys::Win32::{
    System::LibraryLoader::{BeginUpdateResourceW, EndUpdateResourceW, UpdateResourceW},
    UI::WindowsAndMessaging::RT_VERSION,
};

// VERSIONINFO blocks have byte lengths and DWORD alignment. Text value lengths
// count UTF-16 words including the terminator. Binary values count bytes.
#[derive(Default)]
struct Version(Vec<u16>);
impl Version {
    fn align(&mut self) {
        if self.0.len() % 2 != 0 {
            self.0.push(0);
        }
    }
    fn text(&mut self, value: &str) {
        self.0.extend(value.encode_utf16().chain([0]));
    }
    fn block(&mut self, key: &str, size: u16, kind: u16, body: impl FnOnce(&mut Self)) {
        self.align();
        let start = self.0.len();
        self.0.extend([0, size, kind]);
        self.text(key);
        self.align();
        body(self);
        self.0[start] = ((self.0.len() - start) * 2) as u16;
    }
    fn field(&mut self, key: &str, value: &str) {
        self.block(key, value.encode_utf16().count() as u16 + 1, 1, |v| {
            v.text(value)
        });
    }
}

pub(super) fn set_session_title(path: &Path, title: &str, file: &str) -> io::Result<()> {
    let mut data = Version::default();
    let version = env!("CARGO_PKG_VERSION");
    let major: u32 = env!("CARGO_PKG_VERSION_MAJOR").parse().unwrap();
    let minor: u32 = env!("CARGO_PKG_VERSION_MINOR").parse().unwrap();
    let patch: u32 = env!("CARGO_PKG_VERSION_PATCH").parse().unwrap();
    let ms = major << 16 | minor;
    let ls = patch << 16;
    data.block("VS_VERSION_INFO", 52, 0, |v| {
        // VS_FIXEDFILEINFO for a Windows application.
        for dword in [
            0xfeef04bd, 0x10000, ms, ls, ms, ls, 0x3f, 0, 0x40004, 1, 0, 0, 0,
        ] {
            v.0.extend([dword as u16, (dword >> 16) as u16]);
        }
        v.block("StringFileInfo", 0, 1, |v| {
            v.block("000004b0", 0, 1, |v| {
                v.field("CompanyName", "Playmark");
                v.field("FileDescription", title);
                v.field("FileVersion", version);
                v.field("InternalName", "Playmark.Session");
                v.field("OriginalFilename", file);
                v.field("ProductName", "Playmark");
                v.field("ProductVersion", version);
            });
        });
        v.block("VarFileInfo", 0, 1, |v| {
            v.block("Translation", 4, 0, |v| v.0.extend([0, 1200]));
        });
    });
    let path: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: both buffers live until the update is committed or discarded.
    // The C# compiler emits a language-neutral version resource with ID 1.
    unsafe {
        let edit = BeginUpdateResourceW(path.as_ptr(), 0);
        if edit.is_null() {
            return Err(io::Error::last_os_error());
        }
        let ok = UpdateResourceW(
            edit,
            RT_VERSION,
            1u16 as _,
            0,
            data.0.as_ptr().cast(),
            (data.0.len() * 2) as u32,
        );
        if ok == 0 {
            let err = io::Error::last_os_error();
            EndUpdateResourceW(edit, 1);
            return Err(err);
        }
        if EndUpdateResourceW(edit, 0) == 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}
