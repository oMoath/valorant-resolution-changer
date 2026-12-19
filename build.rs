//! Puts the icon and version info into the .exe.
//!
//! There's no manifest on purpose: both linkers add a default one and winit
//! sets DPI awareness at runtime. If no resource compiler is installed (rc.exe
//! or windres) the build still works, the file just gets the default icon in
//! Explorer.

use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=build.rs");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest_dir = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap_or_default());
    let out_dir = PathBuf::from(std::env::var_os("OUT_DIR").unwrap_or_default());
    let rc_path_str = |p: PathBuf| p.to_string_lossy().replace('\\', "/");
    let icon = rc_path_str(manifest_dir.join("assets").join("icon.ico"));

    let env = |name: &str| std::env::var(name).unwrap_or_default();
    let version = env("CARGO_PKG_VERSION");
    let numeric = format!(
        "{},{},{},0",
        env("CARGO_PKG_VERSION_MAJOR"),
        env("CARGO_PKG_VERSION_MINOR"),
        env("CARGO_PKG_VERSION_PATCH")
    );
    let description = env("CARGO_PKG_DESCRIPTION");

    let rc = format!(
        r#"#pragma code_page(65001)
1 ICON "{icon}"

1 VERSIONINFO
FILEVERSION {numeric}
PRODUCTVERSION {numeric}
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "CompanyName", "Moath"
      VALUE "FileDescription", "{description}"
      VALUE "FileVersion", "{version}"
      VALUE "InternalName", "valorant-resolution-changer"
      VALUE "LegalCopyright", "MIT License"
      VALUE "OriginalFilename", "valorant-resolution-changer.exe"
      VALUE "ProductName", "Valorant Resolution Changer"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
    );
    let rc_file = out_dir.join("app.rc");
    if let Err(err) = std::fs::write(&rc_file, rc) {
        println!("cargo:warning=Could not write resource script: {err}");
        return;
    }

    if let Err(err) = embed_resource::compile(&rc_file, embed_resource::NONE).manifest_optional() {
        println!("cargo:warning=Icon not embedded: {err}");
    }
}
