use super::macho::{
    expand_loader_token, is_system_library, parse_otool_id, parse_otool_l, parse_otool_rpaths,
};
use crate::common::{Result, copy_file, run_program};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    fs,
    path::{Path, PathBuf},
    process::Command,
};

pub struct MachoRoot<'a> {
    pub staged: PathBuf,
    pub origin: PathBuf,
    pub desired_rpath: &'a str,
}

struct QueueItem {
    staged: PathBuf,
    origin: PathBuf,
    desired_rpath: String,
    is_dylib: bool,
}

pub fn bundle_dependencies(
    bundle: &Path,
    roots: &[MachoRoot<'_>],
    extra_search_dirs: &[PathBuf],
) -> Result<()> {
    let frameworks_dir = bundle.join("Contents/Frameworks");
    fs::create_dir_all(&frameworks_dir)?;

    let mut canonical_to_name: HashMap<PathBuf, String> = HashMap::new();
    let mut used_names: HashSet<String> = HashSet::new();
    let mut queue: VecDeque<QueueItem> = roots
        .iter()
        .map(|root| QueueItem {
            staged: root.staged.clone(),
            origin: root.origin.clone(),
            desired_rpath: root.desired_rpath.to_string(),
            is_dylib: false,
        })
        .collect();

    while let Some(item) = queue.pop_front() {
        make_writable(&item.staged)?;
        let self_id = if item.is_dylib {
            otool_id(&item.origin)?
        } else {
            None
        };
        let deps = otool_deps(&item.origin, self_id.as_deref())?;
        let origin_rpaths = otool_rpaths(&item.origin)?;
        let origin_dir = item.origin.parent().unwrap_or_else(|| Path::new("/"));

        for dep in deps {
            if is_system_library(&dep) {
                continue;
            }
            let resolved = resolve_dependency(&dep, origin_dir, &origin_rpaths, extra_search_dirs)?;
            let canonical = fs::canonicalize(&resolved).unwrap_or(resolved);
            let bundled_name = if let Some(existing) = canonical_to_name.get(&canonical) {
                existing.clone()
            } else {
                let candidate = dep_basename(&dep, &canonical)?;
                let name = unique_name(&candidate, &used_names);
                used_names.insert(name.clone());
                canonical_to_name.insert(canonical.clone(), name.clone());

                let dest = frameworks_dir.join(&name);
                copy_file(&canonical, &dest)?;
                make_writable(&dest)?;
                run_program(
                    "install_name_tool",
                    ["-id", &format!("@rpath/{name}"), &path_str(&dest)],
                )?;
                queue.push_back(QueueItem {
                    staged: dest,
                    origin: canonical.clone(),
                    desired_rpath: "@loader_path".to_string(),
                    is_dylib: true,
                });
                name
            };

            let new_ref = format!("@rpath/{bundled_name}");
            if dep != new_ref {
                run_program(
                    "install_name_tool",
                    ["-change", &dep, &new_ref, &path_str(&item.staged)],
                )?;
            }
        }

        rewrite_rpaths(&item.staged, &item.desired_rpath)?;
    }

    Ok(())
}

pub fn verify_bundle_macho_links(bundle: &Path) -> Result<()> {
    let frameworks_dir = bundle.join("Contents/Frameworks");
    let mut files = Vec::new();
    collect_files(&bundle.join("Contents/MacOS"), &mut files)?;
    collect_files(&bundle.join("Contents/Resources/resources"), &mut files)?;
    collect_files(&frameworks_dir, &mut files)?;

    let mut errors = Vec::new();
    for file in files {
        let is_dylib = file.extension().and_then(|e| e.to_str()) == Some("dylib");
        let self_id = if is_dylib { otool_id(&file)? } else { None };
        for dep in otool_deps(&file, self_id.as_deref())? {
            if is_system_library(&dep) {
                continue;
            }
            match dep.strip_prefix("@rpath/") {
                Some(name) if frameworks_dir.join(name).is_file() => {}
                Some(name) => errors.push(format!(
                    "{}: missing bundled @rpath dependency {name}",
                    file.display()
                )),
                None => errors.push(format!(
                    "{}: non-system dependency not rewritten to @rpath: {dep}",
                    file.display()
                )),
            }
        }
        for rpath in otool_rpaths(&file)? {
            if !rpath.starts_with('@') {
                errors.push(format!(
                    "{}: host-specific LC_RPATH still present: {rpath}",
                    file.display()
                ));
            }
        }
    }

    if !errors.is_empty() {
        return Err(format!(
            "macOS bundle linkage verification failed:\n  {}",
            errors.join("\n  ")
        )
        .into());
    }
    Ok(())
}

fn resolve_dependency(
    dep: &str,
    origin_dir: &Path,
    origin_rpaths: &[String],
    extra_search_dirs: &[PathBuf],
) -> Result<PathBuf> {
    if let Some(candidate) = expand_loader_token(dep, origin_dir)
        && candidate.is_file()
    {
        return Ok(candidate);
    }

    if let Some(rel) = dep.strip_prefix("@rpath/") {
        for rpath in origin_rpaths {
            if let Some(base) = expand_loader_token(rpath, origin_dir) {
                let candidate = base.join(rel);
                if candidate.is_file() {
                    return Ok(candidate);
                }
            }
        }
        let sibling = origin_dir.join(rel);
        if sibling.is_file() {
            return Ok(sibling);
        }
        for dir in extra_search_dirs {
            let candidate = dir.join(rel);
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }

    if let Some(name) = Path::new(dep).file_name() {
        for dir in extra_search_dirs {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }

    Err(format!(
        "could not resolve macOS dylib dependency '{dep}' referenced from {}",
        origin_dir.display()
    )
    .into())
}

fn rewrite_rpaths(staged: &Path, desired_rpath: &str) -> Result<()> {
    let existing = otool_rpaths(staged)?;
    let mut has_desired = false;
    for rpath in existing {
        if rpath == desired_rpath {
            has_desired = true;
        } else if !rpath.starts_with('@') {
            run_program(
                "install_name_tool",
                ["-delete_rpath", &rpath, &path_str(staged)],
            )?;
        }
    }
    if !has_desired {
        run_program(
            "install_name_tool",
            ["-add_rpath", desired_rpath, &path_str(staged)],
        )?;
    }
    Ok(())
}

fn dep_basename(dep: &str, canonical: &Path) -> Result<String> {
    Path::new(dep)
        .file_name()
        .or_else(|| canonical.file_name())
        .and_then(|n| n.to_str())
        .map(ToOwned::to_owned)
        .ok_or_else(|| format!("invalid dylib name for '{dep}'").into())
}

fn unique_name(candidate: &str, used: &HashSet<String>) -> String {
    if !used.contains(candidate) {
        return candidate.to_string();
    }
    let stem = candidate.strip_suffix(".dylib").unwrap_or(candidate);
    for idx in 2.. {
        let next = format!("{stem}-{idx}.dylib");
        if !used.contains(&next) {
            return next;
        }
    }
    unreachable!()
}

pub fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    if !dir.is_dir() {
        return Ok(());
    }
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_file() {
            out.push(path);
        }
    }
    out.sort();
    Ok(())
}

fn otool_deps(path: &Path, self_id: Option<&str>) -> Result<Vec<String>> {
    Ok(parse_otool_l(&run_otool(["-L", &path_str(path)])?, self_id))
}

fn otool_id(path: &Path) -> Result<Option<String>> {
    Ok(parse_otool_id(&run_otool(["-D", &path_str(path)])?))
}

fn otool_rpaths(path: &Path) -> Result<Vec<String>> {
    Ok(parse_otool_rpaths(&run_otool(["-l", &path_str(path)])?))
}

fn run_otool<const N: usize>(args: [&str; N]) -> Result<String> {
    let output = Command::new("otool").args(args).output()?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("otool {:?} failed: {}", args, stderr.trim()).into());
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

pub fn make_writable(path: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(path)?.permissions();
        perms.set_mode(perms.mode() | 0o200);
        fs::set_permissions(path, perms)?;
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
    Ok(())
}

fn path_str(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}
