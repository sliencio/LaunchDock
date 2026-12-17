use crate::model::TargetKind;
use std::path::Path;
use url::Url;

const MAX_NAME_CHARS: usize = 80;

pub fn validate_name(name: &str) -> Result<String, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("名称不能为空".into());
    }
    if trimmed.chars().count() > MAX_NAME_CHARS {
        return Err(format!("名称不能超过 {MAX_NAME_CHARS} 个字符"));
    }
    Ok(trimmed.to_string())
}

/// Confirms the target is something LaunchDock can hand to the system, and
/// returns the trimmed value to store.
pub fn validate_target(kind: TargetKind, target: &str) -> Result<String, String> {
    let target = target.trim();
    if target.is_empty() {
        return Err("目标不能为空".into());
    }

    match kind {
        TargetKind::Url => {
            let parsed = Url::parse(target)
                .map_err(|_| "网址格式无效，请填写完整的 http(s):// 地址".to_string())?;
            if !matches!(parsed.scheme(), "http" | "https") {
                return Err("仅支持 HTTP/HTTPS 网址".into());
            }
            Ok(target.to_string())
        }
        TargetKind::File => {
            let path = Path::new(target);
            if !path.exists() {
                return Err(format!("文件不存在或已被移动：{target}"));
            }
            if !path.is_file() {
                return Err(format!("这不是文件：{target}"));
            }
            Ok(target.to_string())
        }
        TargetKind::Directory => {
            let path = Path::new(target);
            if !path.exists() {
                return Err(format!("文件夹不存在或已被移动：{target}"));
            }
            if !path.is_dir() {
                return Err(format!("这不是文件夹：{target}"));
            }
            Ok(target.to_string())
        }
        TargetKind::App => {
            validate_app(Path::new(target))?;
            Ok(target.to_string())
        }
    }
}

/// Checks and trims custom command line arguments. Only applications accept
/// arguments; `.lnk` shortcuts (Windows) and `.desktop` entries (Linux) cannot
/// receive them reliably, so they are rejected.
pub fn validate_args(kind: TargetKind, target: &str, args: &str) -> Result<String, String> {
    let args = args.trim();
    if args.is_empty() {
        return Ok(String::new());
    }
    if kind != TargetKind::App {
        return Err("只有「应用」类型支持自定义启动参数".into());
    }
    if args.chars().count() > 2000 {
        return Err("启动参数不能超过 2000 个字符".into());
    }
    shell_words::split(args)
        .map_err(|err| format!("启动参数格式无效（请检查引号是否成对）：{err}"))?;

    #[cfg(target_os = "windows")]
    {
        let ext = Path::new(target)
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if ext == "lnk" {
            // A shortcut accepts whatever its target accepts; resolve it and
            // check the program that would actually receive the arguments.
            let resolved = crate::shortcut::resolve(Path::new(target))?;
            if !crate::shortcut::supports_args(&resolved.program) {
                return Err(format!(
                    "快捷方式指向的 {} 不支持自定义参数（需为 .exe/.com/.bat/.cmd/.ps1）",
                    resolved.program.display()
                ));
            }
        }
    }

    #[cfg(target_os = "linux")]
    {
        let is_desktop = Path::new(target)
            .extension()
            .and_then(|ext| ext.to_str())
            == Some("desktop");
        if is_desktop {
            return Err("桌面启动项（.desktop）不支持自定义参数".into());
        }
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    let _ = target;

    Ok(args.to_string())
}

/// Best-effort display name when the user leaves the name field empty.
pub fn default_link_name(kind: TargetKind, target: &str) -> String {
    match kind {
        TargetKind::Url => Url::parse(target)
            .ok()
            .and_then(|url| {
                let host = url.host_str()?.trim_start_matches("www.");
                Some(github_repository(&url, host).unwrap_or(host).to_string())
            })
            .filter(|host| !host.is_empty())
            .unwrap_or_else(|| target.to_string()),
        _ => {
            let path = Path::new(target);
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or(target)
                .to_string();
            strip_app_suffix(&name)
        }
    }
}

fn github_repository<'a>(url: &'a Url, host: &str) -> Option<&'a str> {
    if host != "github.com" {
        return None;
    }

    let mut segments = url.path_segments()?;
    let owner = segments.next()?;
    let segment = segments.next()?;
    const SECTIONS: &[&str] = &[
        "about", "account", "apps", "codespaces", "collections", "contact", "enterprise", "events",
        "explore", "features", "issues", "login", "logout", "marketplace", "new", "notifications",
        "organizations", "orgs", "pricing", "pulls", "search", "security", "settings", "signup",
        "sponsors", "topics", "trending", "users",
    ];
    if owner.is_empty()
        || !owner.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
        || SECTIONS.iter().any(|section| owner.eq_ignore_ascii_case(section))
    {
        return None;
    }

    let repository = if segment.to_ascii_lowercase().ends_with(".git") {
        &segment[..segment.len() - 4]
    } else {
        segment
    };
    (!repository.is_empty()
        && repository.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.')))
    .then_some(repository)
}

fn strip_app_suffix(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    for suffix in [".exe", ".lnk", ".bat", ".cmd", ".com", ".ps1", ".desktop", ".app", ".command"] {
        if lower.ends_with(suffix) && name.len() > suffix.len() {
            return name[..name.len() - suffix.len()].to_string();
        }
    }
    name.to_string()
}

#[cfg(target_os = "windows")]
fn validate_app(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Err(format!("应用不存在或已被移动：{}", path.display()));
    }
    let ext = path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    const ALLOWED: &[&str] = &["exe", "lnk", "bat", "cmd", "com", "ps1"];
    if path.is_dir() || !ALLOWED.contains(&ext.as_str()) {
        return Err("请选择 .exe、.lnk 或脚本文件作为应用".into());
    }
    Ok(())
}

#[cfg(target_os = "macos")]
pub fn is_shell_script(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ["sh", "bash", "zsh", "command"].iter().any(|item| ext.eq_ignore_ascii_case(item)))
}

#[cfg(target_os = "macos")]
fn validate_app(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;

    if !path.exists() {
        return Err(format!("应用不存在或已被移动：{}", path.display()));
    }
    if path.is_dir() {
        if path.extension().and_then(|ext| ext.to_str()) != Some("app") {
            return Err("请选择 .app 应用包或可执行文件".into());
        }
        return Ok(());
    }
    let meta = std::fs::metadata(path).map_err(|err| format!("无法读取应用信息：{err}"))?;
    if meta.is_file() && is_shell_script(path) {
        return Ok(());
    }
    if meta.permissions().mode() & 0o111 == 0 {
        return Err("应用或脚本需要可执行权限".into());
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn validate_app(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;

    if !path.exists() {
        return Err(format!("应用不存在或已被移动：{}", path.display()));
    }
    let meta = std::fs::metadata(path).map_err(|err| format!("无法读取应用信息：{err}"))?;
    let is_desktop = path.extension().and_then(|ext| ext.to_str()) == Some("desktop");
    let is_executable = meta.is_file() && meta.permissions().mode() & 0o111 != 0;
    if !is_desktop && !is_executable {
        return Err("请选择可执行文件或 .desktop 启动项".into());
    }
    Ok(())
}

#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
fn validate_app(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Err(format!("应用不存在或已被移动：{}", path.display()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_path(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("launchdock-validate-{}", crate::model::new_id()));
        fs::create_dir_all(&dir).unwrap();
        dir.join(name)
    }

    #[test]
    fn url_accepts_http_and_https() {
        assert_eq!(
            validate_target(TargetKind::Url, " https://example.com ").unwrap(),
            "https://example.com"
        );
        assert!(validate_target(TargetKind::Url, "http://example.com/a?b=c").is_ok());
    }

    #[test]
    fn url_rejects_other_schemes_and_garbage() {
        assert!(validate_target(TargetKind::Url, "ftp://example.com").is_err());
        assert!(validate_target(TargetKind::Url, "file:///etc/passwd").is_err());
        assert!(validate_target(TargetKind::Url, "example.com").is_err());
        assert!(validate_target(TargetKind::Url, "   ").is_err());
    }

    #[test]
    fn names_are_trimmed_and_bounded() {
        assert_eq!(validate_name("  工作  ").unwrap(), "工作");
        assert!(validate_name("").is_err());
        assert!(validate_name(&"字".repeat(81)).is_err());
        assert!(validate_name(&"字".repeat(80)).is_ok());
    }

    #[test]
    fn file_and_directory_kinds_are_checked() {
        let file = temp_path("note.txt");
        fs::write(&file, "hello").unwrap();
        let dir = file.parent().unwrap().to_path_buf();

        assert!(validate_target(TargetKind::File, file.to_str().unwrap()).is_ok());
        assert!(validate_target(TargetKind::File, dir.to_str().unwrap()).is_err());
        assert!(validate_target(TargetKind::Directory, dir.to_str().unwrap()).is_ok());
        assert!(validate_target(TargetKind::Directory, file.to_str().unwrap()).is_err());

        let missing = dir.join("missing.txt");
        assert!(validate_target(TargetKind::File, missing.to_str().unwrap()).is_err());
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn windows_app_must_be_launchable_extension() {
        let exe = temp_path("tool.exe");
        fs::write(&exe, b"stub").unwrap();
        let ps1 = temp_path("tool.PS1");
        fs::write(&ps1, b"stub").unwrap();
        let txt = temp_path("tool.txt");
        fs::write(&txt, b"stub").unwrap();

        assert!(validate_target(TargetKind::App, exe.to_str().unwrap()).is_ok());
        assert!(validate_target(TargetKind::App, ps1.to_str().unwrap()).is_ok());
        assert!(validate_target(TargetKind::App, txt.to_str().unwrap()).is_err());
    }

    #[test]
    fn default_names_are_friendly() {
        assert_eq!(
            default_link_name(TargetKind::Url, "https://www.example.com/docs"),
            "example.com"
        );
        assert_eq!(
            default_link_name(TargetKind::File, "C:\\tools\\notepad.exe"),
            "notepad"
        );
        assert_eq!(
            default_link_name(TargetKind::Directory, "/home/me/Documents"),
            "Documents"
        );
    }

    #[test]
    fn github_repository_urls_use_the_repository_name() {
        for (target, name) in [
            ("https://github.com/sliencio/LaunchDock", "LaunchDock"),
            ("https://github.com/sliencio/LaunchDock.git", "LaunchDock"),
            ("https://github.com/sliencio/LaunchDock/issues/8", "LaunchDock"),
            ("https://github.com/sliencio", "github.com"),
            ("https://github.com/topics/desktop", "github.com"),
            ("https://github.com/orgs/example/repositories", "github.com"),
            ("https://example.com/sliencio/LaunchDock", "example.com"),
        ] {
            assert_eq!(default_link_name(TargetKind::Url, target), name);
        }
    }

    #[test]
    fn args_belong_to_apps_and_must_be_well_formed() {
        assert_eq!(
            validate_args(TargetKind::App, "C:\\tools\\tool.exe", r#"--profile "work file""#)
                .unwrap(),
            r#"--profile "work file""#
        );
        assert_eq!(
            validate_args(TargetKind::App, "C:\\tools\\tool.exe", "   ").unwrap(),
            ""
        );
        assert!(validate_args(TargetKind::Url, "https://example.com", "--x").is_err());
        assert!(validate_args(TargetKind::File, "C:\\a.txt", "--x").is_err());
        assert!(validate_args(TargetKind::App, "C:\\tools\\tool.exe", "--x \"unbalanced").is_err());
        assert!(validate_args(TargetKind::App, "C:\\tools\\tool.exe", &"--x ".repeat(1000)).is_err());
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn lnk_shortcuts_follow_their_target() {
        let dir = std::env::temp_dir().join(format!("launchdock-lnk-{}", crate::model::new_id()));
        fs::create_dir_all(&dir).unwrap();

        let exe = dir.join("tool.exe");
        fs::write(&exe, b"stub").unwrap();
        let notes = dir.join("notes.txt");
        fs::write(&notes, b"hi").unwrap();

        let make_link = |target: &std::path::Path, name: &str| {
            let mut link = lnk::ShellLink::new_simple(target).unwrap();
            link.set_arguments(Some("--from-link".into()));
            let path = dir.join(name);
            link.save(&path).unwrap();
            path
        };

        // The shortcut points at an executable, so arguments are allowed.
        let exe_link = make_link(&exe, "tool.lnk");
        assert_eq!(
            validate_args(TargetKind::App, exe_link.to_str().unwrap(), "--x").unwrap(),
            "--x"
        );

        // The shortcut points at a document, so it cannot take arguments.
        let notes_link = make_link(&notes, "notes.lnk");
        let error =
            validate_args(TargetKind::App, notes_link.to_str().unwrap(), "--x").unwrap_err();
        assert!(error.contains("不支持"), "{error}");

        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn broken_shortcuts_are_rejected_with_a_reason() {
        let dir = std::env::temp_dir().join(format!("launchdock-lnk-{}", crate::model::new_id()));
        fs::create_dir_all(&dir).unwrap();
        let broken = dir.join("broken.lnk");
        fs::write(&broken, b"not a shortcut").unwrap();

        let error = validate_args(TargetKind::App, broken.to_str().unwrap(), "--x").unwrap_err();
        assert!(error.contains("快捷方式"), "{error}");

        let _ = fs::remove_dir_all(&dir);
    }
}
