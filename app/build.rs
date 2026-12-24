//! Embeds the Flick icon and version information into the Windows executable,
//! so Explorer, the taskbar and file properties show the Flick branding instead
//! of the generic application icon.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    println!("cargo:rerun-if-changed=assets/flick.ico");

    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("manifest dir"));
    let ico = manifest.join("assets").join("flick.ico");
    let out = PathBuf::from(env::var("OUT_DIR").expect("out dir"));
    let rc_path = out.join("flick.rc");
    let res_path = out.join("flick.res");
    let local_ico = out.join("flick.ico");

    fs::copy(&ico, &local_ico).expect("copy flick.ico into OUT_DIR");

    let version = env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.1.0".to_string());
    let mut parts: Vec<u32> = version
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .take(4)
        .map(|s| s.parse::<u32>().unwrap_or(0))
        .collect();
    parts.resize(4, 0);
    let numeric_version = format!("{},{},{},{}", parts[0], parts[1], parts[2], parts[3]);

    let rc = format!(
        "1 ICON \"flick.ico\"\n\
         1 VERSIONINFO\n\
         FILEVERSION {numeric_version}\n\
         PRODUCTVERSION {numeric_version}\n\
         FILEFLAGSMASK 0x3fL\n\
         FILEFLAGS 0x0L\n\
         FILEOS 0x40004L\n\
         FILETYPE 0x1L\n\
         FILESUBTYPE 0x0L\n\
         BEGIN\n\
           BLOCK \"StringFileInfo\"\n\
           BEGIN\n\
             BLOCK \"040904b0\"\n\
             BEGIN\n\
               VALUE \"CompanyName\", \"Flick\"\n\
               VALUE \"FileDescription\", \"Flick - Lightweight Windows Task Manager\"\n\
               VALUE \"FileVersion\", \"{version}\"\n\
               VALUE \"InternalName\", \"Flick\"\n\
               VALUE \"OriginalFilename\", \"Flick.exe\"\n\
               VALUE \"ProductName\", \"Flick\"\n\
               VALUE \"ProductVersion\", \"{version}\"\n\
             END\n\
           END\n\
           BLOCK \"VarFileInfo\"\n\
           BEGIN\n\
             VALUE \"Translation\", 0x409, 1200\n\
           END\n\
         END\n",
        numeric_version = numeric_version,
        version = version,
    );
    fs::write(&rc_path, rc).expect("write flick.rc");

    let Some(rc_exe) = find_rc() else {
        println!(
            "cargo:warning=rc.exe not found; Flick.exe will not embed its icon resource (install the Windows SDK)"
        );
        return;
    };
    let status = Command::new(&rc_exe)
        .current_dir(&out)
        .arg("/nologo")
        .arg("/fo")
        .arg(&res_path)
        .arg(&rc_path)
        .status();
    match status {
        Ok(s) if s.success() => {
            // The MSVC linker merges the .res file passed as a positional argument.
            println!("cargo:rustc-link-arg={}", res_path.display());
        }
        Ok(s) => panic!("rc.exe failed with status {s}"),
        Err(e) => panic!("failed to run {}: {e}", rc_exe.display()),
    }
}

fn find_rc() -> Option<PathBuf> {
    for key in ["WindowsSdkVerBinPath", "WindowsSdkBinPath"] {
        if let Some(dir) = env::var_os(key) {
            let dir = PathBuf::from(dir);
            for candidate in [dir.join("x64").join("rc.exe"), dir.join("rc.exe")] {
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }

    let kits = env::var_os("ProgramFiles(x86)")
        .or_else(|| env::var_os("ProgramFiles"))
        .map(PathBuf::from)?;
    let bins = kits.join("Windows Kits").join("10").join("bin");
    let mut versions: Vec<PathBuf> = fs::read_dir(&bins)
        .ok()?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    versions.sort();
    for version in versions.iter().rev() {
        let rc = version.join("x64").join("rc.exe");
        if rc.is_file() {
            return Some(rc);
        }
    }

    if let Some(paths) = env::var_os("PATH") {
        for dir in env::split_paths(&paths) {
            let rc = dir.join("rc.exe");
            if rc.is_file() {
                return Some(rc);
            }
        }
    }
    let _ = Path::new("");
    None
}
