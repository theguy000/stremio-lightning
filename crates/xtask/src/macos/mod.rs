mod dylibs;
mod macho;

use crate::common::{
    Result, chmod_executable, copy_file, remove_dir_if_exists, remove_file_if_exists,
    required_executable_file, required_file, root, run_command, run_program, stage_runtime_bins,
};
use crate::{APP_NAME, MACOS_APP_BUNDLE, NATIVE_BIN};
use dylibs::{MachoRoot, bundle_dependencies, collect_files, verify_bundle_macho_links};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

const MACOS_DEPLOYMENT_TARGET: &str = "12.0";

pub fn macos_dmg_name() -> String {
    let arch = match env::consts::ARCH {
        "aarch64" => "arm64",
        other => other,
    };
    format!("Stremio_Lightning_macOS-{arch}.dmg")
}

pub fn package_macos() -> Result<()> {
    if env::consts::OS != "macos" {
        return Err(
            "cargo xtask package-macos must be run on macOS so otool, install_name_tool, codesign, and hdiutil match the host architecture"
                .into(),
        );
    }

    let root = root();
    let native_dir = root.join("crates/stremio-lightning");
    let macos_assets = root.join("assets/macos");
    let dist_dir = root.join("dist");
    let bundle = dist_dir.join(MACOS_APP_BUNDLE);
    let contents = bundle.join("Contents");
    let executable_dir = contents.join("MacOS");
    let resources_dir = contents.join("Resources");
    let staged_resources = resources_dir.join("resources");
    let frameworks_dir = contents.join("Frameworks");
    let executable = executable_dir.join(NATIVE_BIN);
    let info_plist = macos_assets.join("Info.plist");
    let entitlements_src = macos_assets.join("entitlements.plist");
    let icon_src = root.join("assets/icons/128x128.png");

    required_file(&info_plist, "restore assets/macos/Info.plist")?;
    required_file(&entitlements_src, "restore assets/macos/entitlements.plist")?;
    required_file(&icon_src, "restore assets/icons/128x128.png")?;
    for name in ["stream-server", "ffmpeg", "ffprobe"] {
        required_executable_file(
            native_dir.join(format!("resources/{name}")),
            "cargo xtask setup-macos",
        )?;
    }
    let mpv_library = macos_mpv_library()?;

    println!("==> Building native macOS client...");
    let mut build = Command::new("cargo");
    build
        .args(["build", "-p", NATIVE_BIN, "--release"])
        .env("MACOSX_DEPLOYMENT_TARGET", MACOS_DEPLOYMENT_TARGET);
    run_command(&mut build)?;

    remove_dir_if_exists(&bundle)?;
    fs::create_dir_all(&executable_dir)?;
    fs::create_dir_all(&resources_dir)?;
    fs::create_dir_all(&frameworks_dir)?;
    fs::create_dir_all(&dist_dir)?;

    let built_bin = root.join(format!("target/release/{NATIVE_BIN}"));
    copy_file(&built_bin, &executable)?;
    copy_file(&info_plist, contents.join("Info.plist"))?;
    stage_runtime_bins(
        &native_dir.join("resources"),
        &staged_resources,
        &["stream-server", "ffmpeg", "ffprobe"],
        true,
    )?;
    chmod_executable(&executable)?;

    println!("==> Generating macOS AppIcon.icns...");
    build_icns(&icon_src, &resources_dir.join("AppIcon.icns"))?;

    println!("==> Bundling transitive Mach-O dylibs...");
    let search_dirs = macos_library_search_dirs(&mpv_library);
    let macho_roots = [
        MachoRoot {
            staged: executable.clone(),
            origin: built_bin,
            desired_rpath: "@executable_path/../Frameworks",
        },
        MachoRoot {
            staged: staged_resources.join("ffmpeg"),
            origin: native_dir.join("resources/ffmpeg"),
            desired_rpath: "@executable_path/../../Frameworks",
        },
        MachoRoot {
            staged: staged_resources.join("ffprobe"),
            origin: native_dir.join("resources/ffprobe"),
            desired_rpath: "@executable_path/../../Frameworks",
        },
        MachoRoot {
            staged: staged_resources.join("stream-server"),
            origin: native_dir.join("resources/stream-server"),
            desired_rpath: "@executable_path/../../Frameworks",
        },
    ];
    bundle_dependencies(&bundle, &macho_roots, &search_dirs)?;

    println!("==> Verifying macOS bundle linkage...");
    verify_bundle_macho_links(&bundle)?;

    println!("==> Signing macOS app bundle...");
    sign_bundle(&bundle, &entitlements_src)?;

    let dmg_path = dist_dir.join(macos_dmg_name());
    println!("==> Creating macOS DMG: {}...", dmg_path.display());
    create_dmg(&bundle, &dmg_path)?;

    println!("==> macOS app bundle ready: {}", bundle.display());
    println!("==> macOS DMG ready: {}", dmg_path.display());
    Ok(())
}

fn build_icns(png_src: &Path, icns_out: &Path) -> Result<()> {
    let iconset = root().join("target/macos/AppIcon.iconset");
    remove_dir_if_exists(&iconset)?;
    fs::create_dir_all(&iconset)?;

    for (name, size) in [
        ("icon_16x16.png", "16"),
        ("icon_16x16@2x.png", "32"),
        ("icon_32x32.png", "32"),
        ("icon_32x32@2x.png", "64"),
        ("icon_128x128.png", "128"),
        ("icon_128x128@2x.png", "256"),
        ("icon_256x256.png", "256"),
        ("icon_256x256@2x.png", "512"),
        ("icon_512x512.png", "512"),
        ("icon_512x512@2x.png", "1024"),
    ] {
        let dest = iconset.join(name);
        run_program(
            "sips",
            [
                "-z",
                size,
                size,
                &png_src.to_string_lossy(),
                "--out",
                &dest.to_string_lossy(),
            ],
        )?;
    }

    run_program(
        "iconutil",
        [
            "-c",
            "icns",
            &iconset.to_string_lossy(),
            "-o",
            &icns_out.to_string_lossy(),
        ],
    )
}

fn sign_bundle(bundle: &Path, entitlements: &Path) -> Result<()> {
    let identity = env::var("APPLE_SIGNING_IDENTITY")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "-".to_string());
    let hardened = identity != "-";

    // Sign bottom-up (Frameworks, then helper binaries, then the app bundle) rather than relying
    // on deprecated `--deep`, which can miss nested Mach-O binaries or invalidate signatures.
    let mut nested = Vec::new();
    collect_files(&bundle.join("Contents/Frameworks"), &mut nested)?;
    collect_files(&bundle.join("Contents/Resources/resources"), &mut nested)?;
    for path in nested {
        codesign(&path, &identity, None, hardened)?;
    }

    codesign(bundle, &identity, Some(entitlements), true)?;
    run_program(
        "codesign",
        ["--verify", "--deep", "--strict", &bundle.to_string_lossy()],
    )
}

fn codesign(
    target: &Path,
    identity: &str,
    entitlements: Option<&Path>,
    runtime_options: bool,
) -> Result<()> {
    let mut args = vec![
        "--force".to_string(),
        "--sign".to_string(),
        identity.to_string(),
    ];
    if identity != "-" {
        args.push("--timestamp".to_string());
    }
    if runtime_options {
        args.push("--options".to_string());
        args.push("runtime".to_string());
    }
    if let Some(ent) = entitlements {
        args.push("--entitlements".to_string());
        args.push(ent.to_string_lossy().into_owned());
    }
    args.push(target.to_string_lossy().into_owned());
    run_program("codesign", args)
}

fn create_dmg(bundle: &Path, dmg_path: &Path) -> Result<()> {
    let staging = root().join("target/macos/dmg-root");
    remove_dir_if_exists(&staging)?;
    fs::create_dir_all(&staging)?;
    remove_file_if_exists(dmg_path)?;

    let staged_app = staging.join(MACOS_APP_BUNDLE);
    run_program(
        "ditto",
        [
            bundle.to_string_lossy().into_owned(),
            staged_app.to_string_lossy().into_owned(),
        ],
    )?;

    #[cfg(unix)]
    std::os::unix::fs::symlink("/Applications", staging.join("Applications"))?;

    run_program(
        "hdiutil",
        [
            "create",
            "-volname",
            APP_NAME,
            "-srcfolder",
            &staging.to_string_lossy(),
            "-ov",
            "-format",
            "UDZO",
            &dmg_path.to_string_lossy(),
        ],
    )
}

fn macos_mpv_library() -> Result<PathBuf> {
    for dir in macos_library_search_dirs_base() {
        for name in ["libmpv.dylib", "libmpv.2.dylib"] {
            let path = dir.join(name);
            if path.is_file() {
                return Ok(path);
            }
        }
    }
    Err(
        "missing libmpv.dylib for macOS bundle. Set MPV_DIR or STREMIO_LIGHTNING_MPV_DIR to an mpv prefix, or install mpv with Homebrew"
            .into(),
    )
}

fn macos_library_search_dirs(mpv_library: &Path) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(parent) = mpv_library.parent() {
        dirs.push(parent.to_path_buf());
    }
    dirs.extend(macos_library_search_dirs_base());
    dirs
}

fn macos_library_search_dirs_base() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = ["MPV_DIR", "STREMIO_LIGHTNING_MPV_DIR", "HOMEBREW_PREFIX"]
        .into_iter()
        .filter_map(env::var_os)
        .map(|p| PathBuf::from(p).join("lib"))
        .collect();
    dirs.extend([
        root().join("crates/stremio-lightning/mpv-dev/lib"),
        PathBuf::from("/opt/homebrew/opt/mpv/lib"),
        PathBuf::from("/opt/homebrew/opt/ffmpeg/lib"),
        PathBuf::from("/opt/homebrew/lib"),
        PathBuf::from("/usr/local/opt/mpv/lib"),
        PathBuf::from("/usr/local/opt/ffmpeg/lib"),
        PathBuf::from("/usr/local/lib"),
    ]);
    dirs
}
