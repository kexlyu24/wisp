use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=assets/icons/wisp.manifest");
    println!("cargo:rerun-if-changed=assets/icons/wisp.ico");
    println!("cargo:rerun-if-changed=Cargo.toml");
    println!("cargo:rerun-if-env-changed=CARGO_PKG_VERSION");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let version = env!("CARGO_PKG_VERSION");
    let major: u16 = env!("CARGO_PKG_VERSION_MAJOR")
        .parse()
        .expect("PE version major");
    let minor: u16 = env!("CARGO_PKG_VERSION_MINOR")
        .parse()
        .expect("PE version minor");
    let patch: u16 = env!("CARGO_PKG_VERSION_PATCH")
        .parse()
        .expect("PE version patch");
    let revision = u16::from(version.ends_with("+hf"));
    let numeric = format!("{major},{minor},{patch},{revision}");

    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR not set"));
    let icon = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/icons/wisp.ico");
    let obj = out_dir.join("wisp-resources.o");
    let rc = out_dir.join("wisp.rc");
    let manifest = out_dir.join("wisp.manifest");
    fs::write(
        &manifest,
        include_str!("assets/icons/wisp.manifest").replace("@VERSION@", &numeric.replace(',', ".")),
    )
    .expect("write Wisp manifest");
    let icon = icon.to_string_lossy().replace('\\', "/");
    let manifest = manifest.to_string_lossy().replace('\\', "/");
    fs::write(
        &rc,
        format!(
            r#"1 ICON "{icon}"
1 24 "{manifest}"
1 VERSIONINFO
FILEVERSION {numeric}
PRODUCTVERSION {numeric}
FILEFLAGSMASK 0x3fL
FILEOS 0x40004L
FILETYPE 0x1L
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "CompanyName", "kexlyu24"
      VALUE "FileDescription", "Wisp — Animated Windows desktop notch"
      VALUE "FileVersion", "{version}"
      VALUE "InternalName", "wisp"
      VALUE "LegalCopyright", "Copyright (c) kexlyu24 (MIT License)"
      VALUE "OriginalFilename", "wisp.exe"
      VALUE "ProductName", "Wisp"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x0409, 1200
  END
END
"#
        ),
    )
    .expect("write Wisp resource script");

    let candidates = [
        "windres",
        "x86_64-w64-mingw32-windres",
        r"C:\msys64\mingw64\bin\windres.exe",
        r"C:\ProgramData\mingw64\mingw64\bin\windres.exe",
        r"C:\mingw64\bin\windres.exe",
    ];

    for tool in candidates {
        let status = Command::new(tool)
            .args(["-i"])
            .arg(&rc)
            .args(["-o"])
            .arg(&obj)
            .args(["-O", "coff", "--codepage=65001"])
            .status();
        if let Ok(s) = status {
            if s.success() {
                println!("cargo:rustc-link-arg-bin=wisp={}", obj.display());
                return;
            }
        }
    }

    panic!("windres failed or was not found; install MinGW binutils to embed Wisp resources");
}
