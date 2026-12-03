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
        #[cfg(target_os = "macos")]
        if crate::validate::is_shell_script(Path::new(&link.target)) {
            return launch_shell_in_terminal(link, &args);
        }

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

#[cfg(target_os = "macos")]
fn terminal_script_command(program: &Path, args: &[String]) -> Result<String, String> {
    let absolute_program = if program.is_absolute() {
        program.to_path_buf()
    } else {
        std::env::current_dir().map_err(|err| format!("无法读取当前目录：{err}"))?.join(program)
    };
    let program = absolute_program.as_path();
    let text = std::fs::read_to_string(program)
        .map_err(|err| format!("无法读取脚本：{err}"))?;
    let shebang = text.lines().next().unwrap_or("").strip_prefix("#!").unwrap_or("").trim();
    let (interpreter, interpreter_args) = if shebang.is_empty() {
        (match program.extension().and_then(|ext| ext.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
            "zsh" => "/bin/zsh",
            _ => "/bin/bash",
        }, Vec::new())
    } else {
        let parts = shell_words::split(shebang).map_err(|err| format!("脚本解释器格式无效：{err}"))?;
        let executable = parts.first().ok_or("脚本解释器为空")?;
        let name = Path::new(executable).file_name().and_then(|name| name.to_str()).unwrap_or("");
        let shell_index = if name == "env" {
            if parts.get(1).is_some_and(|part| part == "-S") { 2 } else { 1 }
        } else { 0 };
        let shell = parts.get(shell_index).and_then(|part| Path::new(part).file_name()).and_then(|part| part.to_str()).unwrap_or("");
        let executable = match shell {
            "sh" => "/bin/sh",
            "bash" => "/bin/bash",
            "zsh" => "/bin/zsh",
            _ => return Err(format!("不支持的脚本解释器：{shebang}，请使用 sh、bash 或 zsh")),
        };
        (executable, parts.into_iter().skip(shell_index + 1).collect())
    };
    let parent = program.parent().filter(|dir| !dir.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let mut command = format!("cd -- {} && {}", shell_words::quote(&parent.to_string_lossy()), interpreter);
    for arg in &interpreter_args {
        command.push(' ');
        command.push_str(&shell_words::quote(arg));
    }
    command.push(' ');
    command.push_str(&shell_words::quote(&program.to_string_lossy()));
    for arg in args {
        command.push(' ');
        command.push_str(&shell_words::quote(arg));
    }
    Ok(command)
}

#[cfg(target_os = "macos")]
fn launch_shell_in_terminal(link: &LinkItem, args: &str) -> Result<(), String> {
    let parsed = shell_words::split(args).map_err(|err| format!("启动参数格式无效：{err}"))?;
    let command = terminal_script_command(Path::new(&link.target), &parsed)?;
    let output = Command::new("osascript")
        .arg("-e")
        .arg("on run argv\n  tell application \"Terminal\"\n    activate\n    do script (item 1 of argv)\n  end tell\nend run")
        .arg(&command)
        .output()
        .map_err(|err| format!("无法打开终端：{err}"))?;
    if !output.status.success() {
        return Err(format!("无法在终端启动「{}」：{}", link.name, String::from_utf8_lossy(&output.stderr).trim()));
    }
    Ok(())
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

#[cfg(all(test, target_os = "macos"))]
mod macos_shell_tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn shell_script_runs_without_execute_bit_with_safe_arguments_and_working_directory() {
        let dir = std::env::temp_dir().join(format!("launchdock shell ' {}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let script = dir.join("test ' script.sh");
        std::fs::write(&script, "#!/usr/bin/env bash\nprintf '%s\\n' \"$PWD\" \"$1\" \"$2\" > output.txt\n").unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert!(validate_target(TargetKind::App, script.to_str().unwrap()).is_ok());
        let args = vec!["work file".into(), "$(touch injected) 'quoted'".into()];
        let command = terminal_script_command(&script, &args).unwrap();
        assert!(Command::new("/bin/sh").arg("-c").arg(command).status().unwrap().success());
        let output = std::fs::read_to_string(dir.join("output.txt")).unwrap();
        assert_eq!(output.lines().collect::<Vec<_>>(), vec![dir.to_str().unwrap(), args[0].as_str(), args[1].as_str()]);
        assert!(!dir.join("injected").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn shell_shebang_options_and_defaults_are_preserved() {
        let dir = std::env::temp_dir().join(format!("launchdock-shell-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let script = dir.join("test.sh");
        std::fs::write(&script, "#!/bin/sh -e\nexit 0\n").unwrap();
        assert!(terminal_script_command(&script, &[]).unwrap().contains("/bin/sh -e "));
        std::fs::write(&script, "echo hello\n").unwrap();
        assert!(terminal_script_command(&script, &[]).unwrap().contains("/bin/bash "));
        std::fs::write(&script, "#!/usr/bin/python3\n").unwrap();
        assert!(terminal_script_command(&script, &[]).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
