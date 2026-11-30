use std::path::{Path, PathBuf};

pub fn is_system_library(path: &str) -> bool {
    path.starts_with("/System/Library/")
        || path.starts_with("/usr/lib/")
        || path.starts_with("/Library/Apple/")
}

pub fn parse_otool_l(output: &str, self_id: Option<&str>) -> Vec<String> {
    let mut deps = Vec::new();
    for line in output.lines().skip(1) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let path = trimmed
            .split(" (compatibility version")
            .next()
            .unwrap_or(trimmed)
            .trim();
        if path.is_empty() || self_id == Some(path) {
            continue;
        }
        deps.push(path.to_string());
    }
    deps
}

pub fn parse_otool_id(output: &str) -> Option<String> {
    output
        .lines()
        .nth(1)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
}

pub fn parse_otool_rpaths(output: &str) -> Vec<String> {
    let mut rpaths = Vec::new();
    let mut in_rpath = false;
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("cmd ") {
            in_rpath = trimmed == "cmd LC_RPATH";
            continue;
        }
        if in_rpath && let Some(rest) = trimmed.strip_prefix("path ") {
            let value = rest.split(" (offset").next().unwrap_or(rest).trim();
            if !value.is_empty() {
                rpaths.push(value.to_string());
            }
            in_rpath = false;
        }
    }
    rpaths
}

pub fn expand_loader_token(raw: &str, loader_dir: &Path) -> Option<PathBuf> {
    if let Some(rel) = raw
        .strip_prefix("@loader_path/")
        .or_else(|| raw.strip_prefix("@executable_path/"))
    {
        return Some(loader_dir.join(rel));
    }
    if raw == "@loader_path" || raw == "@executable_path" {
        return Some(loader_dir.to_path_buf());
    }
    if Path::new(raw).is_absolute() {
        return Some(PathBuf::from(raw));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_otool_l_and_filters_self_id() {
        let out = "/opt/homebrew/opt/mpv/lib/libmpv.2.dylib:\n\
\t/opt/homebrew/opt/mpv/lib/libmpv.2.dylib (compatibility version 2.0.0, current version 2.5.0)\n\
\t@rpath/libavcodec.61.dylib (compatibility version 61.0.0, current version 61.19.100)\n\
\t/usr/lib/libSystem.B.dylib (compatibility version 1.0.0, current version 1351.0.0)\n";
        let deps = parse_otool_l(out, Some("/opt/homebrew/opt/mpv/lib/libmpv.2.dylib"));
        assert_eq!(
            deps,
            vec!["@rpath/libavcodec.61.dylib", "/usr/lib/libSystem.B.dylib"]
        );
        assert!(is_system_library("/usr/lib/libSystem.B.dylib"));
        assert!(is_system_library(
            "/System/Library/Frameworks/Cocoa.framework/Cocoa"
        ));
        assert!(!is_system_library(
            "/opt/homebrew/opt/mpv/lib/libmpv.2.dylib"
        ));
        assert!(!is_system_library("@rpath/libavcodec.61.dylib"));
    }

    #[test]
    fn parses_otool_id_and_rpaths() {
        let id_out = "libmpv.2.dylib:\n\t@rpath/libmpv.2.dylib\n";
        assert_eq!(
            parse_otool_id(id_out).as_deref(),
            Some("@rpath/libmpv.2.dylib")
        );

        let load_out = "Load command 42\n\
          cmd LC_RPATH\n\
      cmdsize 40\n\
         path @executable_path/../Frameworks (offset 12)\n\
Load command 43\n\
          cmd LC_LOAD_DYLIB\n\
         name /usr/lib/libSystem.B.dylib (offset 24)\n\
Load command 44\n\
          cmd LC_RPATH\n\
      cmdsize 32\n\
         path /opt/homebrew/lib (offset 12)\n";
        assert_eq!(
            parse_otool_rpaths(load_out),
            vec!["@executable_path/../Frameworks", "/opt/homebrew/lib"]
        );
    }

    #[test]
    fn expands_loader_and_executable_tokens() {
        let loader = Path::new("/opt/homebrew/Cellar/ffmpeg/7.1/lib");
        assert_eq!(
            expand_loader_token("@loader_path/libavutil.59.dylib", loader),
            Some(PathBuf::from(
                "/opt/homebrew/Cellar/ffmpeg/7.1/lib/libavutil.59.dylib"
            ))
        );
        assert_eq!(
            expand_loader_token("@executable_path/../lib", loader),
            Some(PathBuf::from("/opt/homebrew/Cellar/ffmpeg/7.1/lib/../lib"))
        );
        assert_eq!(expand_loader_token("@rpath/libmpv.2.dylib", loader), None);
    }
}
