fn main() {
    println!("cargo:rerun-if-changed=native");
    let mut compiler = cc::Build::new();
    compiler
        .cpp(true)
        .std("c++20")
        .warnings(false)
        .flag_if_supported("-fno-strict-aliasing")
        .flag_if_supported("-fwrapv")
        .include("native/hashlibplus")
        .file("native/compat.cpp")
        .file("native/hashlibplus/Base/Hash.cpp")
        .file("native/hashlibplus/Base/HashResult.cpp")
        .file("native/hashlibplus/Utils/BitConverter.cpp");
    if compiler.get_compiler().is_like_msvc() {
        compiler.flag("/EHsc");
    }
    if std::env::var("TARGET").unwrap().contains("windows-gnu") {
        compiler.cpp_link_stdlib_static(true);
    }
    compiler.compile("hexaforge_compat");
}
