use std::path::PathBuf;

fn main() {
    // No context: a given word is translated the same way everywhere, and the file stays short.
    let config = slint_build::CompilerConfiguration::new()
        .with_bundled_translations("lang")
        .with_default_translation_context(slint_build::DefaultTranslationContext::None);
    slint_build::compile_with_config("ui/kolib.slint", config).expect("Slint interface");

    let var = |n: &str| std::env::var(n).expect("Cargo variable");
    // The Kobo has its own build of the engine; everything else is "this computer".
    let target_name = if var("CARGO_CFG_TARGET_ARCH") == "arm" { var("TARGET") } else { "host".into() };
    let engine = PathBuf::from(var("CARGO_MANIFEST_DIR")).join("target/engine").join(target_name);
    println!("cargo:rerun-if-changed=engine/bridge.cpp");
    println!("cargo:rerun-if-changed={}", engine.join("complete").display());
    assert!(engine.join("complete").exists(), "reading engine missing: run `mise run engine` first");
    println!("cargo:rustc-env=ENGINE={}", engine.display());

    let mut c = cc::Build::new();
    c.cpp(true)
        .std("c++17")
        .file("engine/bridge.cpp")
        .include(engine.join("include/crengine-ng"))
        .include(engine.join("include/freetype2"))
        .include(engine.join("include/harfbuzz"))
        .warnings(false);
    // The same definitions crengine was built with (see its .pc file).
    c.define("LINUX", "1").define("_LINUX", "1").define("LVLONG_FILE_SUPPORT", "1");
    if var("CARGO_CFG_TARGET_OS") == "macos" {
        c.define("MACOS", "1").define("CR_EMULATE_GETTEXT", "1");
    }
    c.cpp_link_stdlib(None).compile("bridge");
    println!("cargo:rustc-link-search=native={}", engine.join("lib").display());
    // From most to least dependent: the linker reads them in order.
    for l in ["crengine-ng", "harfbuzz", "freetype", "png16", "jpeg", "unibreak", "z"] {
        println!("cargo:rustc-link-lib=static={l}");
    }
    println!("cargo:rustc-link-lib=c++");
}
