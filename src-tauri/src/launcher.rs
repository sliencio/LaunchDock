use crate::model::{LinkItem, TargetKind};
use crate::validate::{validate_args, validate_target};
use std::path::{Path, PathBuf};
use std::process::Command;
use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

/// A program plus whatever the shortcut wrapping it carries.
struct ResolvedTarget {
    program: PathBuf,
    preset_args: String,
    working_dir: Option<PathBuf>,
}

/// Validates the stored target again (it may have moved since it was added) and
/// hands it to the platform: URLs go to the default browser, everything else to
/// the system's associated handler. Applications with custom arguments are
/// started directly with those arguments instead.
pub fn open_link(app: &AppHandle, link: &LinkItem) -> Result<(), String> {
    validate_target(link.kind, &link.target)
        .map_err(|reason| format!("无法打开「{}」：{reason}", link.name))?;
    let args = validate_args(link.kind, &link.target, &link.args)
        .map_err(|reason| format!("无法打开「{}」：{reason}", link.name))?;

    if link.kind == TargetKind::App {
        if !args.is_empty() {
            return launch_with_args(link, &args);
        }

        #[cfg(target_os = "windows")]
        if let Ok(target) = resolve_target(&link.target) {
            if target
                .program
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("ps1"))
            {
                return launch_program(link, &target, &[]);
            }
        }

        #[cfg(target_os = "linux")]
        {
            if Path::new(&link.target).extension().and_then(|ext| ext.to_str()) == Some("desktop") {
                let status = Command::new("gio")
                    .arg("launch")
                    .arg(&link.target)
                    .status()
                    .map_err(|err| format!("启动「{}」失败：{err}", link.name))?;
                return if status.success() {
                    Ok(())
                } else {
                    Err(format!("启动「{}」失败：{status}", link.name))
                };
            }
            return launch_with_args(link, "");
        }

        #[cfg(target_os = "macos")]
        if Path::new(&link.target).is_file() {
            return launch_with_args(link, "");
        }
    }

    let result = match link.kind {
        TargetKind::Url => app.opener().open_url(link.target.clone(), None::<&str>),
        _ => app.opener().open_path(link.target.clone(), None::<&str>),
    };

    result.map_err(|err| format!("打开「{}」失败：{err}", link.name))
}

fn launch_with_args(link: &LinkItem, args: &str) -> Result<(), String> {
    let parsed = shell_words::split(args).map_err(|err| format!("启动参数格式无效：{err}"))?;
    let target = resolve_target(&link.target)?;
    launch_program(link, &target, &parsed)
}

fn launch_program(link: &LinkItem, target: &ResolvedTarget, args: &[String]) -> Result<(), String> {
    let mut command = build_command(&target.program, &target.preset_args, args)?;
    if let Some(dir) = target
        .working_dir
        .as_deref()
        .or_else(|| target.program.parent())
    {
        command.current_dir(dir);
    }

    command
        .spawn()
        .map_err(|err| format!("启动「{}」失败：{err}", link.name))?;
    Ok(())
}

/// `.lnk` shortcuts are resolved to the program they point at, so argument
/// support follows the target and the shortcut's own arguments are kept.
#[cfg(target_os = "windows")]
fn resolve_target(target: &str) -> Result<ResolvedTarget, String> {
    let resolved = crate::shortcut::resolve(Path::new(target))?;
    Ok(ResolvedTarget {
        program: resolved.program,
        preset_args: resolved.preset_args,
        working_dir: resolved.working_dir,
    })
}

#[cfg(not(target_os = "windows"))]
fn resolve_target(target: &str) -> Result<ResolvedTarget, String> {
    let program = PathBuf::from(target);
    Ok(ResolvedTarget {
        working_dir: program.parent().map(Path::to_path_buf),
        program,
        preset_args: String::new(),
    })
}

#[cfg(target_os = "windows")]
fn build_command(
    program: &Path,
    preset_args: &str,
    args: &[String],
) -> Result<Command, String> {
    use std::os::windows::process::CommandExt;

    let extension = program
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();

    let mut command = match extension.as_str() {
        // Batch files have to be started through the command interpreter.
        // `call` keeps quoted paths with spaces working.
        "bat" | "cmd" => {
            let mut command = Command::new("cmd");
            command.arg("/C").arg("call").arg(program);
            command
        }
        "ps1" => {
            let mut command = Command::new("powershell.exe");
            command.arg("-NoProfile").arg("-File").arg(program);
            command
        }
        "exe" | "com" => Command::new(program),
        _ => {
            return Err(format!(
                "{} 不支持自定义参数（支持 .exe、.com、.bat、.cmd、.ps1）",
                program.display()
            ))
        }
    };

    // The shortcut's own arguments are passed as written, before user arguments.
    if !preset_args.trim().is_empty() {
        command.raw_arg(preset_args);
    }
    command.args(args);
    Ok(command)
}

#[cfg(target_os = "macos")]
fn build_command(
    program: &Path,
    _preset_args: &str,
    args: &[String],
) -> Result<Command, String> {
    if program.is_dir() {
        // Application bundles are launched through `open`, which accepts
        // arguments after `--args`.
        let mut command = Command::new("open");
        command.arg("-a").arg(program);
        if !args.is_empty() {
            command.arg("--args").args(args);
        }
        return Ok(command);
    }

    let mut command = Command::new(program);
    command.args(args);
    Ok(command)
}

#[cfg(target_os = "linux")]
fn build_command(
    program: &Path,
    _preset_args: &str,
    args: &[String],
) -> Result<Command, String> {
    let is_desktop = program.extension().and_then(|ext| ext.to_str()) == Some("desktop");
    if is_desktop {
        return Err("桌面启动项（.desktop）不支持自定义参数".into());
    }

    let mut command = Command::new(program);
    command.args(args);
    Ok(command)
}

#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
fn build_command(
    _program: &Path,
    _preset_args: &str,
    _args: &[String],
) -> Result<Command, String> {
    Err("当前平台不支持自定义启动参数".into())
}

#[cfg(all(test, target_os = "windows"))]
mod tests {
    use super::*;
    use std::fs;

    struct TestDir {
        path: PathBuf,
    }

    impl TestDir {
        fn new(tag: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "launchdock-launch-{tag}-{}",
                crate::model::new_id()
            ));
            fs::create_dir_all(&path).unwrap();
            Self { path }
        }

        fn capture_script(&self) -> (PathBuf, PathBuf) {
            let out = self.path.join("out.txt");
            let bat = self.path.join("capture.bat");
            fs::write(
                &bat,
                format!(
                    "@echo off\r\necho %* > \"{}\"\r\n",
                    out.display()
                ),
            )
            .unwrap();
            (bat, out)
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    fn run_capture_command(command: &mut Command) {
        let status = command.status().expect("command should start");
        assert!(status.success(), "command exited with {status}");
    }

    #[test]
    fn powershell_uses_file_and_passes_quoted_values_as_arguments() {
        let script = Path::new(r"C:\我的脚本\Start Tool.PS1");
        let args = ["-Profile".to_string(), "work file".to_string()];
        let command = build_command(script, "", &args).unwrap();
        assert_eq!(command.get_program(), "powershell.exe");
        let actual: Vec<_> = command.get_args().collect();
        assert_eq!(
            actual,
            ["-NoProfile", "-File", script.to_str().unwrap(), "-Profile", "work file"]
        );
    }

    #[test]
    fn batch_files_receive_preset_and_user_arguments() {
        let dir = TestDir::new("batch");
        let (bat, out) = dir.capture_script();

        let mut command = build_command(&bat, r#"--preset "a b""#, &["--user".into()]).unwrap();
        run_capture_command(&mut command);

        let written = fs::read_to_string(&out).unwrap();
        assert_eq!(written.trim(), r#"--preset "a b" --user"#);
    }

    #[test]
    fn shortcut_arguments_and_user_arguments_reach_the_target() {
        let dir = TestDir::new("shortcut");
        let (bat, out) = dir.capture_script();

        let mut link = lnk::ShellLink::new_simple(&bat).unwrap();
        link.set_arguments(Some("--from-link".into()));
        let link_path = dir.path.join("capture.lnk");
        link.save(&link_path).unwrap();

        let target = resolve_target(link_path.to_str().unwrap()).unwrap();
        assert_eq!(target.preset_args, "--from-link");
        assert_eq!(
            fs::canonicalize(&target.program).unwrap(),
            fs::canonicalize(&bat).unwrap()
        );

        let mut command = build_command(&target.program, &target.preset_args, &["--user".into()])
            .unwrap();
        run_capture_command(&mut command);

        let written = fs::read_to_string(&out).unwrap();
        assert_eq!(written.trim(), "--from-link --user");
    }
}
