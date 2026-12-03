use std::path::{Path, PathBuf};

/// A program LaunchDock can start with arguments, together with what the
/// shortcut itself would apply: stored arguments and a working directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchTarget {
    pub program: PathBuf,
    /// Arguments stored inside the shortcut, passed before user arguments.
    pub preset_args: String,
    pub working_dir: Option<PathBuf>,
}

const MAX_LINK_DEPTH: u8 = 4;

/// Resolves `.lnk` chains down to the program that receives arguments.
/// Non-shortcut paths are returned unchanged.
pub fn resolve(path: &Path) -> Result<LaunchTarget, String> {
    if !is_lnk(path) {
        return Ok(LaunchTarget {
            program: path.to_path_buf(),
            preset_args: String::new(),
            working_dir: path.parent().map(Path::to_path_buf),
        });
    }
    resolve_link(path, 0)
}

pub fn supports_args(program: &Path) -> bool {
    let extension = program
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    matches!(extension.as_str(), "exe" | "com" | "bat" | "cmd" | "ps1")
}

fn resolve_link(path: &Path, depth: u8) -> Result<LaunchTarget, String> {
    if depth >= MAX_LINK_DEPTH {
        return Err(format!(
            "快捷方式嵌套层级过多，无法确定目标：{}",
            path.display()
        ));
    }

    let link = lnk::ShellLink::open(path, lnk::encoding::WINDOWS_1252)
        .map_err(|err| format!("无法解析快捷方式「{}」：{err}", path.display()))?;

    let target = target_of(&link, path).ok_or_else(|| {
        format!(
            "无法从快捷方式读取目标（可能只记录了相对位置）：{}",
            path.display()
        )
    })?;
    let target = PathBuf::from(target);

    if !target.exists() {
        return Err(format!(
            "快捷方式指向的程序不存在：{}",
            target.display()
        ));
    }

    let preset_args = link
        .string_data()
        .command_line_arguments()
        .clone()
        .unwrap_or_default();
    let working_dir = link
        .string_data()
        .working_dir()
        .as_ref()
        .map(PathBuf::from)
        .filter(|dir| dir.is_dir());

    // A shortcut can point at another shortcut; follow the chain and keep the
    // outer arguments first, matching the order the shell would apply them in.
    if is_lnk(&target) {
        let mut nested = resolve_link(&target, depth + 1)?;
        nested.preset_args = join_args(&preset_args, &nested.preset_args);
        if working_dir.is_some() {
            nested.working_dir = working_dir;
        }
        return Ok(nested);
    }

    Ok(LaunchTarget {
        program: target,
        preset_args,
        working_dir,
    })
}

/// Reads the target path from LINK_INFO, falling back to the relative path
/// stored next to the shortcut.
fn target_of(link: &lnk::ShellLink, link_path: &Path) -> Option<String> {
    if let Some(info) = link.link_info().as_ref() {
        if let Some(target) = info_target(info) {
            return Some(target);
        }
    }

    let relative = link.string_data().relative_path().as_ref()?;
    if relative.trim().is_empty() {
        return None;
    }
    let base = link_path.parent().unwrap_or_else(|| Path::new(""));
    Some(base.join(relative).to_string_lossy().into_owned())
}

fn info_target(info: &lnk::LinkInfo) -> Option<String> {
    let mut base = if info
        .link_info_flags()
        .has_common_network_relative_link_and_path_suffix()
    {
        info.common_network_relative_link().as_ref()?.name()
    } else {
        info.local_base_path_unicode()
            .clone()
            .or_else(|| info.local_base_path().map(str::to_string))?
    };

    let suffix = info
        .common_path_suffix_unicode()
        .clone()
        .unwrap_or_else(|| info.common_path_suffix().to_string());
    if !suffix.is_empty() {
        if !base.ends_with('\\') && !base.ends_with('/') {
            base.push('\\');
        }
        base.push_str(&suffix);
    }
    Some(base)
}

fn join_args(first: &str, second: &str) -> String {
    match (first.trim(), second.trim()) {
        ("", "") => String::new(),
        ("", second) => second.to_string(),
        (first, "") => first.to_string(),
        (first, second) => format!("{first} {second}"),
    }
}

fn is_lnk(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("lnk"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "launchdock-shortcut-{tag}-{}",
            crate::model::new_id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn make_link(dir: &Path, target: &Path, args: Option<&str>) -> PathBuf {
        let mut link = lnk::ShellLink::new_simple(target).unwrap();
        if let Some(args) = args {
            link.set_arguments(Some(args.to_string()));
        }
        let path = dir.join(format!("{}.lnk", crate::model::new_id()));
        link.save(&path).unwrap();
        path
    }

    fn canonical(path: &Path) -> PathBuf {
        fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
    }

    #[test]
    fn resolves_target_and_keeps_shortcut_arguments() {
        let dir = temp_dir("resolve");
        let exe = dir.join("tool.exe");
        fs::write(&exe, b"stub").unwrap();
        let link = make_link(&dir, &exe, Some(r#"--preset "a b""#));

        let resolved = resolve(&link).unwrap();
        assert_eq!(canonical(&resolved.program), canonical(&exe));
        assert_eq!(resolved.preset_args, r#"--preset "a b""#);
        assert_eq!(
            resolved.working_dir.as_deref().map(canonical),
            Some(canonical(&dir))
        );
        assert!(supports_args(&resolved.program));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn supports_only_launchable_programs() {
        assert!(supports_args(Path::new("C:\\a\\tool.exe")));
        assert!(supports_args(Path::new("C:\\a\\run.BAT")));
        assert!(supports_args(Path::new("C:\\a\\run.cmd")));
        assert!(supports_args(Path::new("C:\\a\\run.PS1")));
        assert!(!supports_args(Path::new("C:\\a\\notes.txt")));
        assert!(!supports_args(Path::new("C:\\a\\doc.pdf")));
    }

    #[test]
    fn non_shortcut_paths_pass_through() {
        let resolved = resolve(Path::new("C:\\tools\\tool.exe")).unwrap();
        assert_eq!(resolved.program, PathBuf::from("C:\\tools\\tool.exe"));
        assert!(resolved.preset_args.is_empty());
    }

    #[test]
    fn nested_shortcuts_are_followed() {
        let dir = temp_dir("nested");
        let exe = dir.join("tool.exe");
        fs::write(&exe, b"stub").unwrap();
        let inner = make_link(&dir, &exe, Some("--inner"));
        let outer = make_link(&dir, &inner, Some("--outer"));

        let resolved = resolve(&outer).unwrap();
        assert_eq!(canonical(&resolved.program), canonical(&exe));
        assert_eq!(resolved.preset_args, "--outer --inner");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_target_is_reported() {
        let dir = temp_dir("missing");
        let exe = dir.join("tool.exe");
        fs::write(&exe, b"stub").unwrap();
        let link = make_link(&dir, &exe, None);
        fs::remove_file(&exe).unwrap();

        let error = resolve(&link).unwrap_err();
        assert!(error.contains("不存在"), "{error}");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_shortcuts_are_reported() {
        let dir = temp_dir("corrupt");
        let path = dir.join("broken.lnk");
        fs::write(&path, b"this is not a shortcut").unwrap();

        let error = resolve(&path).unwrap_err();
        assert!(error.contains("无法解析快捷方式"), "{error}");

        let _ = fs::remove_dir_all(&dir);
    }
}
