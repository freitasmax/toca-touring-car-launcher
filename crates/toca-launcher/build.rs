fn main() {
    rea_launcher_build::Resources::new("TOCA", "TOCA Touring Car Championship launcher")
        .file_name("Jogar TOCA.exe")
        .icon("../../pacote/icone.png")
        .embed()
        .unwrap();
    let out = std::env::var("OUT_DIR").unwrap();
    let def = std::path::Path::new(&out).join("exports.def");
    std::fs::write(&def, "EXPORTS\n    RTSSHooksCompatibility DATA\n").unwrap();
    println!("cargo:rustc-link-arg-bins={}", def.display());
}
