//! Embeds what goes with the game: every file under `TOCA_PAYLOAD` (made by
//! `pacote/montar.sh`). Without that variable the build installs the game alone.
//!
//! And the version information, the icon and the manifest, which keeps
//! Windows from asking for an administrator.

use std::path::{Path, PathBuf};
use std::{env, fs};

fn main() {
    payload();
    println!("cargo:rerun-if-changed=build.rs");
    rea_launcher_build::Resources::new("TOCA Setup", "TOCA Touring Car Championship installer")
        .file_name("TOCASetup.exe")
        .icon("../../pacote/icone-instalador.png")
        .embed()
        .unwrap();
    // RivaTuner reads this from the program itself (`win32.rs`).
    let def = Path::new(&env::var_os("OUT_DIR").expect("OUT_DIR")).join("exports.def");
    fs::write(&def, "EXPORTS\n    RTSSHooksCompatibility DATA\n").expect("exports.def");
    println!("cargo:rustc-link-arg-bins={}", def.display());
}

/// What the game can't do without.
const NEEDED: [&str; 5] = [
    "Jogar TOCA.exe",
    "converter.exe",
    "game/SDL3.dll",
    "game/ddraw.dll",
    "game/dplayx.dll",
];

/// The installer writes these itself.
const OWN: [&str; 3] = ["TOCASetup.exe", "installed.txt", "tocafix.ini"];

fn payload() {
    println!("cargo:rerun-if-env-changed=TOCA_PAYLOAD");
    let mut files = Vec::new();
    if let Some(root) = env::var_os("TOCA_PAYLOAD").map(PathBuf::from) {
        println!("cargo:rerun-if-changed={}", root.display());
        collect(&root, "", &mut files);
        files.sort();
        for name in NEEDED {
            assert!(files.iter().any(|(n, _)| n == name), "no {name} to install");
        }
        for name in OWN {
            assert!(files.iter().all(|(n, _)| n != name), "{name} among them");
        }
    }
    let list: String = files
        .iter()
        .map(|(name, path)| {
            println!("cargo:rerun-if-changed={}", path.display());
            format!("    ({name:?}, include_bytes!({path:?})),\n")
        })
        .collect();
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR")).join("payload.rs");
    fs::write(out, format!("&[\n{list}]\n")).expect("payload.rs");
}

fn collect(dir: &Path, prefix: &str, files: &mut Vec<(String, PathBuf)>) {
    for entry in fs::read_dir(dir).expect("the payload") {
        let path = entry.expect("the payload").path();
        let name = path.file_name().and_then(|n| n.to_str()).expect("a name");
        let name = format!("{prefix}{name}");
        if path.is_dir() {
            collect(&path, &format!("{name}/"), files);
        } else {
            files.push((name, path));
        }
    }
}
