fn main() {
    // `winit_host` embeds the 128x128 PNG directly; recompile if it is redrawn.
    println!("cargo:rerun-if-changed=../../assets/icons/128x128.png");
    println!("cargo:rerun-if-env-changed=MPV_DEV_DIR");
    println!("cargo:rerun-if-env-changed=MPV_DIR");
    println!("cargo:rerun-if-env-changed=STREMIO_LIGHTNING_MPV_DIR");
    match std::env::var("CARGO_CFG_TARGET_OS").as_deref() {
        Ok("windows") => link_windows_mpv(),
        Ok("macos") => link_macos_mpv(),
        _ => {}
    }
    // Called unconditionally on every host because `embed-resource` is a `cfg(windows)`
    // build-dependency and a runtime `cfg!` branch would fail name resolution on non-Windows.
    embed_windows_resources();
}

#[cfg(windows)]
fn embed_windows_resources() {
    println!("cargo:rerun-if-changed=stremio-lightning.rc");
    println!("cargo:rerun-if-changed=stremio-lightning.exe.manifest");
    println!("cargo:rerun-if-changed=../../assets/icons/favicon.ico");
    println!("cargo:rerun-if-env-changed=CARGO_PKG_VERSION");

    let version = std::env::var("CARGO_PKG_VERSION").expect("CARGO_PKG_VERSION is set by cargo");
    let numeric = version.split(['-', '+']).next().unwrap_or("0");
    let mut parts = numeric.split('.');
    let major = parts.next().filter(|s| !s.is_empty()).unwrap_or("0");
    let minor = parts.next().filter(|s| !s.is_empty()).unwrap_or("0");
    let patch = parts.next().filter(|s| !s.is_empty()).unwrap_or("0");
    let macros = [
        format!("VERSION_MAJOR={major}"),
        format!("VERSION_MINOR={minor}"),
        format!("VERSION_PATCH={patch}"),
        format!("VERSION_STR=\"{version}\""),
    ];
    embed_resource::compile("stremio-lightning.rc", embed_resource::ParamsMacros(macros))
        .manifest_required()
        .expect("failed to embed Windows resources");
}

#[cfg(not(windows))]
fn embed_windows_resources() {}

/// On Windows libmpv is linked from the import library that `cargo xtask setup-windows`
/// downloads, and its DLL is copied next to the executable.
fn link_windows_mpv() {
    let manifest = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let dev = std::env::var_os("MPV_DEV_DIR").map_or_else(|| manifest.join("mpv-dev"), Into::into);
    let lib = dev.join("mpv.lib");
    assert!(
        lib.exists(),
        "mpv.lib not found in {}\nRun `cargo xtask setup-windows`, or set MPV_DEV_DIR.",
        dev.display()
    );
    println!("cargo:rustc-link-search=native={}", dev.display());
    println!("cargo:rerun-if-changed={}", lib.display());
    println!("cargo:rustc-link-lib=delayimp");
    println!("cargo:rustc-link-arg-bin=stremio-lightning=/DELAYLOAD:libmpv-2.dll");

    let dll = manifest.join("resources/libmpv-2.dll");
    println!("cargo:rerun-if-changed={}", dll.display());
    let out_dir = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let profile_dir = out_dir.ancestors().nth(3).unwrap();
    if let Err(error) = std::fs::copy(&dll, profile_dir.join("libmpv-2.dll")) {
        println!(
            "cargo:warning=could not copy {} beside the executable: {error}",
            dll.display()
        );
    }
}

/// On macOS libmpv is installed via Homebrew (`brew install mpv`), outside the default linker
/// search path on Apple Silicon (`/opt/homebrew/opt/mpv/lib`).
fn link_macos_mpv() {
    let manifest = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let roots = ["MPV_DIR", "STREMIO_LIGHTNING_MPV_DIR"]
        .into_iter()
        .filter_map(std::env::var_os)
        .map(std::path::PathBuf::from)
        .chain([
            manifest.join("mpv-dev"),
            std::path::PathBuf::from("/opt/homebrew/opt/mpv"),
            std::path::PathBuf::from("/usr/local/opt/mpv"),
            std::path::PathBuf::from("/opt/homebrew"),
            std::path::PathBuf::from("/usr/local"),
        ]);

    for root in roots {
        let lib = root.join("lib");
        if lib.join("libmpv.dylib").exists() || lib.join("libmpv.2.dylib").exists() {
            println!("cargo:rustc-link-search=native={}", lib.display());
            return;
        }
    }
}
