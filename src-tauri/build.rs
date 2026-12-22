use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=companion/Session.cs");
    println!("cargo:rerun-if-changed=icons/icon.ico");
    let compiler = PathBuf::from(env::var_os("WINDIR").unwrap())
        .join(r"Microsoft.NET\Framework64\v4.0.30319\csc.exe");
    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("Playmark.Session.exe");
    let status = Command::new(compiler)
        .args([
            "/nologo",
            "/target:winexe",
            "/platform:x64",
            "/optimize+",
            r"/win32icon:icons\icon.ico",
            "/r:System.Windows.Forms.dll",
            "/r:System.Drawing.dll",
        ])
        .arg(format!("/out:{}", output.display()))
        .arg(r"companion\Session.cs")
        .status()
        .expect("The .NET Framework 4.x C# compiler is required");
    assert!(status.success(), "Could not build the session window");
    tauri_build::build()
}
