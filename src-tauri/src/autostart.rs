// Launch at login. macOS uses a per-user LaunchAgent that runs the current
// executable once per login; Windows flips the LogonTrigger of the silent
// elevation task instead of adding a Run-key entry, because the task already
// starts the elevated instance at login and a second entry would launch a
// limited duplicate next to it.

#[cfg(target_os = "macos")]
use std::path::{Path, PathBuf};

#[cfg(target_os = "macos")]
const LABEL: &str = "com.franktappo.app";

/// Applies a user toggle immediately; errors leave the stored setting alone.
pub fn set(enabled: bool) -> Result<(), String> {
    apply(enabled)
}

/// Startup reconciliation. The Windows task is registered with an enabled
/// logon trigger, so the default-on path skips a PowerShell round trip; only a
/// persisted "off" has to be enforced.
pub fn reconcile(enabled: bool) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    if enabled {
        return Ok(());
    }
    apply(enabled)
}

#[cfg(target_os = "macos")]
fn apply(enabled: bool) -> Result<(), String> {
    apply_at(&plist_path()?, enabled)
}

#[cfg(target_os = "macos")]
fn apply_at(path: &Path, enabled: bool) -> Result<(), String> {
    if !enabled {
        return match std::fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(format!("failed to remove {}: {error}", path.display())),
        };
    }
    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
    let executable = executable.canonicalize().unwrap_or(executable);
    let executable = executable
        .to_str()
        .ok_or("the executable path is not valid UTF-8")?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|error| format!("failed to create {}: {error}", dir.display()))?;
    }
    std::fs::write(path, plist(executable))
        .map_err(|error| format!("failed to write {}: {error}", path.display()))
}

#[cfg(target_os = "windows")]
fn apply(enabled: bool) -> Result<(), String> {
    crate::elevation::apply_logon_trigger(enabled)
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn apply(_enabled: bool) -> Result<(), String> {
    Ok(())
}

#[cfg(target_os = "macos")]
fn plist_path() -> Result<PathBuf, String> {
    let home = std::env::var_os("HOME").ok_or("HOME is not set")?;
    Ok(PathBuf::from(home)
        .join("Library/LaunchAgents")
        .join(format!("{LABEL}.plist")))
}

#[cfg(target_os = "macos")]
fn plist(executable: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>Label</key>
	<string>{label}</string>
	<key>ProgramArguments</key>
	<array>
		<string>{executable}</string>
	</array>
	<key>RunAtLoad</key>
	<true/>
	<key>LimitLoadToSessionType</key>
	<string>Aqua</string>
</dict>
</plist>
"#,
        label = LABEL,
        executable = escape_xml(executable),
    )
}

#[cfg(target_os = "macos")]
fn escape_xml(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn launch_agent_runs_the_executable_once_per_login() {
        let plist = plist("/Applications/Frank Tappo.app/Contents/MacOS/frank-tappo");
        assert!(plist.contains("<string>com.franktappo.app</string>"));
        assert!(
            plist.contains(
                "<string>/Applications/Frank Tappo.app/Contents/MacOS/frank-tappo</string>"
            )
        );
        assert!(plist.contains("<key>RunAtLoad</key>\n\t<true/>"));
        assert!(plist.contains("<key>LimitLoadToSessionType</key>\n\t<string>Aqua</string>"));
    }

    #[test]
    fn launch_agent_escapes_the_executable_path() {
        let plist = plist("/tmp/a & <b>/frank-tappo");
        assert!(plist.contains("<string>/tmp/a &amp; &lt;b&gt;/frank-tappo</string>"));
        assert!(!plist.contains("<b>"));
    }

    #[test]
    fn writes_a_valid_launch_agent_and_removes_it_again() {
        let dir =
            std::env::temp_dir().join(format!("frank-tappo-launch-agent-{}", std::process::id()));
        let path = dir.join("com.franktappo.app.plist");

        apply_at(&path, true).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("<key>RunAtLoad</key>"));
        let lint = std::process::Command::new("/usr/bin/plutil")
            .arg("-lint")
            .arg(&path)
            .output()
            .unwrap();
        assert!(
            lint.status.success(),
            "plutil rejected the launch agent: {}",
            String::from_utf8_lossy(&lint.stdout)
        );

        apply_at(&path, false).unwrap();
        assert!(!path.exists());
        apply_at(&path, false).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
