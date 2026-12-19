//! Build script: renders the PlayForge logo (vector, via tiny-skia, shared with the
//! player through src/logo_art.rs) into a multi-size .ico and a PNG, then embeds the
//! icon, the manifest (common controls v6, per-monitor DPI) and version info.

#![allow(clippy::field_reassign_with_default)]

use std::{env, fs, path::PathBuf};

include!("src/logo_art.rs");

fn write_ico(path: &PathBuf, sizes: &[u32]) {
    let pngs: Vec<Vec<u8>> = sizes.iter().map(|&s| render_logo(s).encode_png().expect("png")).collect();
    let mut out = Vec::new();
    out.extend_from_slice(&[0, 0, 1, 0]);
    out.extend_from_slice(&(sizes.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * sizes.len() as u32;
    for (i, &s) in sizes.iter().enumerate() {
        let b = if s >= 256 { 0 } else { s as u8 };
        out.extend_from_slice(&[b, b, 0, 0, 1, 0, 32, 0]);
        out.extend_from_slice(&(pngs[i].len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += pngs[i].len() as u32;
    }
    for p in &pngs {
        out.extend_from_slice(p);
    }
    fs::write(path, out).expect("write ico");
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/logo_art.rs");
    println!("cargo:rerun-if-changed=res/playforge.manifest.in");
    let out = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let ico = out.join("playforge.ico");
    write_ico(&ico, &[16, 20, 24, 32, 40, 48, 64, 256]);
    let png = render_logo(256).encode_png().expect("png");
    // The build writes only under OUT_DIR. The PNG in docs/assets is
    // committed; after changing the logo, refresh it with
    // `FORGE_WRITE_DOCS_ICON=1 cargo build` and commit it.
    println!("cargo:rerun-if-env-changed=FORGE_WRITE_DOCS_ICON");
    if env::var_os("FORGE_WRITE_DOCS_ICON").is_some() {
        let docs_png = PathBuf::from("docs/assets/playforge-icon.png");
        if fs::read(&docs_png).ok().as_deref() != Some(&png[..]) {
            let _ = fs::create_dir_all("docs/assets");
            let _ = fs::write(&docs_png, &png);
        }
    }

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let ver = env::var("CARGO_PKG_VERSION").expect("version");
    let parts: Vec<u16> = ver.split(['.', '-']).take(3).map(|p| p.parse().unwrap_or(0)).collect();
    let (ma, mi, pa) = (parts[0], parts.get(1).copied().unwrap_or(0), parts.get(2).copied().unwrap_or(0));
    let ver4 = format!("{ma}.{mi}.{pa}.0");
    let manifest = fs::read_to_string("res/playforge.manifest.in").expect("manifest").replace("@VERSION4@", &ver4);
    let manifest_path = out.join("playforge.manifest");
    fs::write(&manifest_path, manifest).expect("write manifest");

    let esc = |p: &PathBuf| p.display().to_string().replace('\\', "\\\\");
    let rc = format!(
        r#"#pragma code_page(65001)
1 ICON "{ico}"
1 24 "{manifest}"
1 VERSIONINFO
FILEVERSION {ma},{mi},{pa},0
PRODUCTVERSION {ma},{mi},{pa},0
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "CompanyName", "Zheer Khalid (zheer.dev)"
      VALUE "FileDescription", "PlayForge media player"
      VALUE "FileVersion", "{ver}"
      VALUE "InternalName", "PlayForge"
      VALUE "LegalCopyright", "Copyright (c) 2026 Zheer Khalid. MIT License."
      VALUE "OriginalFilename", "PlayForge.exe"
      VALUE "ProductName", "PlayForge"
      VALUE "ProductVersion", "{ver}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#,
        ico = esc(&ico),
        manifest = esc(&manifest_path),
    );
    let rc_path = out.join("playforge.rc");
    fs::write(&rc_path, rc).expect("write rc");
    embed_resource::compile(&rc_path, embed_resource::NONE);
    println!("cargo:rustc-link-arg-bins=/MANIFEST:NO");
}
