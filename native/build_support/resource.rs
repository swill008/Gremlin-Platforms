// SPDX-License-Identifier: GPL-3.0-only

// Shared by the `build.rs` of the four shipped programs (`include!`d, so no extra crate
// is downloaded): the icon and the version resource of an exe, made with the Windows
// SDK's own `rc.exe` (the MSVC linker needs the SDK anyway), and the Windows GUI
// subsystem for the programs that have windows.
//
// The version comes from the repository's `version.json` (the same file the installer,
// the release and the updater read). Only the MSVC Windows target is handled; elsewhere
// (`cargo check` for another target) it does nothing.

use std::path::{Path, PathBuf};

/// What an exe gets: its file description and original name for the version resource.
pub struct ExeResource<'a> {
    pub description: &'a str,
    pub original_name: &'a str,
    /// Windows GUI subsystem (no console window) with `main` as the entry point.
    pub windowed: bool,
}

fn json_string(text: &str, key: &str) -> Option<String> {
    let at = text.find(&format!("\"{key}\""))?;
    let rest = &text[at + key.len() + 2..];
    let rest = rest[rest.find(':')? + 1..].trim_start().strip_prefix('"')?;
    Some(rest[..rest.find('"')?].to_string())
}

/// `rc.exe`: the `RC` variable, the SDK folder a developer prompt names, else the newest
/// installed Windows SDK.
fn find_rc() -> Option<PathBuf> {
    if let Ok(rc) = std::env::var("RC") {
        return Some(PathBuf::from(rc));
    }
    if let Ok(bin) = std::env::var("WindowsSdkVerBinPath") {
        let rc = Path::new(&bin).join("x64").join("rc.exe");
        if rc.is_file() {
            return Some(rc);
        }
    }
    let base = PathBuf::from(std::env::var_os("ProgramFiles(x86)")?)
        .join("Windows Kits")
        .join("10")
        .join("bin");
    let mut versions: Vec<PathBuf> = std::fs::read_dir(&base)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.join("x64").join("rc.exe").is_file())
        .collect();
    versions.sort();
    versions.pop().map(|p| p.join("x64").join("rc.exe"))
}

fn rc_text(root: &Path, version: &str, product: &str, res: &ExeResource<'_>) -> String {
    let mut parts: Vec<u32> = version.split('.').filter_map(|p| p.parse().ok()).collect();
    parts.resize(4, 0);
    let (a, b, c, d) = (parts[0], parts[1], parts[2], parts[3]);
    let icon = root.join("gfx").join("icon.ico");
    let icon = icon.to_string_lossy().replace('\\', "/");
    format!(
        "1 ICON \"{icon}\"\n\
         1 VERSIONINFO\n\
         FILEVERSION {a},{b},{c},{d}\n\
         PRODUCTVERSION {a},{b},{c},{d}\n\
         FILEOS 0x40004\n\
         FILETYPE 1\n\
         {{\n\
         BLOCK \"StringFileInfo\" {{ BLOCK \"040904B0\" {{\n\
         VALUE \"CompanyName\", \"Gremlin-Platforms\"\n\
         VALUE \"FileDescription\", \"{desc}\"\n\
         VALUE \"FileVersion\", \"{version}\"\n\
         VALUE \"InternalName\", \"{orig}\"\n\
         VALUE \"LegalCopyright\", \"GPL-3.0-only\"\n\
         VALUE \"OriginalFilename\", \"{orig}\"\n\
         VALUE \"ProductName\", \"{product}\"\n\
         VALUE \"ProductVersion\", \"{version}\"\n\
         }} }}\n\
         BLOCK \"VarFileInfo\" {{ VALUE \"Translation\", 0x0409, 1200 }}\n\
         }}\n",
        desc = res.description,
        orig = res.original_name,
    )
}

/// Emits the link arguments for this crate's binaries. Panics (the build fails) when the
// SDK's `rc.exe` is missing: a program without its icon and version is not shippable.
pub fn embed(res: &ExeResource<'_>) {
    if let Err(message) = try_embed(res) {
        panic!("{message}");
    }
}

fn try_embed(res: &ExeResource<'_>) -> Result<(), String> {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../build_support/resource.rs");
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_os != "windows" || target_env != "msvc" {
        return Ok(());
    }
    let manifest = std::env::var_os("CARGO_MANIFEST_DIR").ok_or("CARGO_MANIFEST_DIR unset")?;
    let root = PathBuf::from(manifest).join("..").join("..").join("..");
    let version_json = root.join("version.json");
    println!("cargo:rerun-if-changed={}", version_json.display());
    println!("cargo:rerun-if-changed={}", root.join("gfx").join("icon.ico").display());
    let text = std::fs::read_to_string(&version_json)
        .map_err(|e| format!("{}: {e}", version_json.display()))?;
    let version = json_string(&text, "version").ok_or("version.json has no version")?;
    let product = json_string(&text, "name").unwrap_or_else(|| "Gremlin-Platforms".into());
    let out = PathBuf::from(std::env::var_os("OUT_DIR").ok_or("OUT_DIR unset")?);
    let rc_file = out.join("exe_resource.rc");
    let res_file = out.join("exe_resource.res");
    std::fs::write(&rc_file, rc_text(&root, &version, &product, res))
        .map_err(|e| format!("{}: {e}", rc_file.display()))?;
    let rc = find_rc().ok_or("rc.exe (Windows SDK) not found: set RC to its path")?;
    let status = std::process::Command::new(rc)
        .args(["/nologo", "/fo"])
        .arg(&res_file)
        .arg(&rc_file)
        .status()
        .map_err(|e| format!("rc.exe did not start: {e}"))?;
    if !status.success() {
        return Err(format!("rc.exe failed on {}", rc_file.display()));
    }
    println!("cargo:rustc-link-arg-bins={}", res_file.display());
    if res.windowed {
        println!("cargo:rustc-link-arg-bins=/SUBSYSTEM:WINDOWS");
        println!("cargo:rustc-link-arg-bins=/ENTRY:mainCRTStartup");
    }
    Ok(())
}
