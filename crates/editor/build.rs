use std::{fs, path::Path};

fn sources(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut files = fs::read_dir(dir)
        .expect("Sources de Capstone 6")
        .map(|entry| entry.unwrap().path())
        .filter(|p| p.extension().is_some_and(|ext| ext == "c"))
        .collect::<Vec<_>>();
    files.sort();
    files
}

fn main() {
    println!("cargo:rerun-if-changed=native");
    let folder = Path::new("native/capstone6");
    let mut cc = cc::Build::new();
    cc.std("c11")
        .warnings(false)
        .include(folder)
        .include(folder.join("include"))
        .define("CAPSTONE_USE_SYS_DYN_MEM", None)
        .define("NDEBUG", None)
        .flag_if_supported("-fno-strict-aliasing")
        .files(sources(folder))
        .file("native/extra.c");
    if cc.get_compiler().is_like_msvc() {
        cc.flag("/FInative/symbols.h");
    } else {
        cc.flag("-include").flag("native/symbols.h");
    }
    for name in ["Alpha", "HPPA", "LoongArch", "Xtensa", "ARC", "WASM"] {
        cc.define(
            &format!("CAPSTONE_HAS_{}", name.to_ascii_uppercase())[..],
            None,
        )
        .files(sources(&folder.join("arch").join(name)));
    }
    cc.compile("hexaforge_capstone6");
}
