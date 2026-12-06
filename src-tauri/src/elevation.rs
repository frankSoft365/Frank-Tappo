// Silent elevation through Task Scheduler, the same pattern Wuwa Tappo uses:
// provisioning asks for UAC once to register a HighestAvailable logon task;
// every later launch is handed to that task, so the pet runs elevated without
// a prompt and keeps receiving input while an elevated game owns the
// foreground (UIPI hides that input from a limited process).

use std::path::Path;
use std::process::Command;

use windows_sys::Win32::Foundation::{CloseHandle, ERROR_CANCELLED, LocalFree};
use windows_sys::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows_sys::Win32::Security::{
    GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TOKEN_USER, TokenElevation, TokenUser,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetExitCodeProcess, OpenProcessToken, WaitForSingleObject, INFINITE,
};
use windows_sys::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;

const TASK_FOLDER: &str = "\\FrankTappo";
const TASK_NAME: &str = "FrankTappo";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn task_full_name() -> String {
    format!("{TASK_FOLDER}\\{TASK_NAME}")
}

pub fn is_elevated() -> bool {
    let mut token = std::ptr::null_mut();
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elevation: TOKEN_ELEVATION = std::mem::zeroed();
        let mut returned = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            (&mut elevation as *mut TOKEN_ELEVATION).cast(),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut returned,
        );
        CloseHandle(token);
        ok != 0 && elevation.TokenIsElevated != 0
    }
}

fn current_sid() -> Option<String> {
    let mut token = std::ptr::null_mut();
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return None;
        }
        let mut size = 0u32;
        GetTokenInformation(token, TokenUser, std::ptr::null_mut(), 0, &mut size);
        if size == 0 {
            CloseHandle(token);
            return None;
        }
        let mut buffer = vec![0u8; size as usize];
        let ok = GetTokenInformation(
            token,
            TokenUser,
            buffer.as_mut_ptr().cast(),
            size,
            &mut size,
        );
        CloseHandle(token);
        if ok == 0 {
            return None;
        }
        let user = &*(buffer.as_ptr() as *const TOKEN_USER);
        let mut wide_sid: *mut u16 = std::ptr::null_mut();
        if ConvertSidToStringSidW(user.User.Sid, &mut wide_sid) == 0 {
            return None;
        }
        let len = (0..)
            .take_while(|&index| *wide_sid.add(index) != 0)
            .count();
        let sid = String::from_utf16_lossy(std::slice::from_raw_parts(wide_sid, len));
        LocalFree(wide_sid.cast());
        Some(sid)
    }
}

fn escape_xml(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

pub fn task_xml(executable: &str, user_sid: &str, logon_enabled: bool) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Description>Frank Tappo silent elevated startup for game input counting</Description>
    <URI>{task}</URI>
  </RegistrationInfo>
  <Principals>
    <Principal id="Author">
      <UserId>{sid}</UserId>
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>HighestAvailable</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <IdleSettings>
      <StopOnIdleEnd>false</StopOnIdleEnd>
      <RestartOnIdle>false</RestartOnIdle>
    </IdleSettings>
  </Settings>
  <Triggers>
    <LogonTrigger>
      <Enabled>{logon_enabled}</Enabled>
      <Delay>PT5S</Delay>
    </LogonTrigger>
  </Triggers>
  <Actions Context="Author">
    <Exec>
      <Command>{command}</Command>
    </Exec>
  </Actions>
</Task>
"#,
        task = escape_xml(&task_full_name()),
        sid = escape_xml(user_sid),
        command = escape_xml(executable),
        logon_enabled = logon_enabled,
    )
}

fn write_task_xml(path: &Path, xml: &str) -> Result<(), String> {
    // schtasks expects the UTF-16 form Task Scheduler itself exports.
    let mut bytes = vec![0xFF, 0xFE];
    for unit in xml.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    std::fs::write(path, bytes).map_err(|error| error.to_string())
}

fn hidden_command(program: &str) -> Command {
    use std::os::windows::process::CommandExt;
    let mut command = Command::new(program);
    command.creation_flags(CREATE_NO_WINDOW);
    command
}

/// Runs schtasks elevated through the UAC consent dialog and waits for it.
fn shell_execute_elevated(file: &str, parameters: &str) -> Result<(), String> {
    let wide = |value: &str| -> Vec<u16> {
        value.encode_utf16().chain(std::iter::once(0)).collect()
    };
    let verb = wide("runas");
    let file = wide(file);
    let parameters = wide(parameters);
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS;
    info.lpVerb = verb.as_ptr();
    info.lpFile = file.as_ptr();
    info.lpParameters = parameters.as_ptr();
    info.nShow = SW_HIDE;
    unsafe {
        if ShellExecuteExW(&mut info) == 0 {
            let error = std::io::Error::last_os_error();
            return Err(match error.raw_os_error() {
                Some(code) if code as u32 == ERROR_CANCELLED => {
                    String::from("administrator authorization was cancelled")
                }
                _ => format!("failed to start the elevated helper: {error}"),
            });
        }
        WaitForSingleObject(info.hProcess, INFINITE);
        let mut code = 1u32;
        GetExitCodeProcess(info.hProcess, &mut code);
        CloseHandle(info.hProcess);
        if code != 0 {
            return Err(format!("the elevated helper exited with code {code}"));
        }
    }
    Ok(())
}

/// Registers (or replaces) the logon task that points at this executable.
pub fn create_task(executable: &Path) -> Result<(), String> {
    let sid = current_sid().ok_or("cannot read the current user SID")?;
    let executable = executable
        .to_str()
        .ok_or("the executable path is not valid UTF-8")?;
    let path = std::env::temp_dir().join(format!("frank-tappo-task-{}.xml", std::process::id()));
    write_task_xml(&path, &task_xml(executable, &sid, true))?;
    let parameters = format!(
        "/create /tn \"{}\" /xml \"{}\" /f",
        task_full_name(),
        path.display()
    );
    let result = shell_execute_elevated("schtasks.exe", &parameters);
    let _ = std::fs::remove_file(&path);
    result.map_err(|error| format!("failed to register the scheduled task: {error}"))
}

/// Asks Task Scheduler to start the registered task; the task launches the
/// executable with the highest available token, so no UAC prompt appears.
pub fn run_task() -> Result<(), String> {
    let output = hidden_command("schtasks.exe")
        .args(["/run", "/tn", &task_full_name()])
        .output()
        .map_err(|error| error.to_string())?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "schtasks /run exited with {:?}: {}",
            output.status.code(),
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

/// Reads the executable path recorded in the task, if the task exists.
fn query_task_exe() -> Option<String> {
    let script = "[Console]::OutputEncoding=[System.Text.Encoding]::UTF8; \
                  $ErrorActionPreference='SilentlyContinue'; \
                  $t=Get-ScheduledTask -TaskPath '\\FrankTappo\\' -TaskName 'FrankTappo'; \
                  if ($t) { $t.Actions.Execute }";
    let output = hidden_command("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    let line = text.lines().map(str::trim).find(|line| !line.is_empty())?;
    Some(line.trim_matches('"').to_string())
}

/// True when the task exists and launches this exact executable; a stale
/// task (app moved or upgraded elsewhere) must not hijack a manual launch.
pub fn task_matches(executable: &Path) -> bool {
    let Some(task_exe) = query_task_exe() else {
        return false;
    };
    match executable.to_str() {
        Some(current) => task_exe.eq_ignore_ascii_case(current),
        None => false,
    }
}

/// Reads whether the task's logon trigger is enabled, if the task exists.
fn query_logon_enabled() -> Option<bool> {
    let script = "[Console]::OutputEncoding=[System.Text.Encoding]::UTF8; \
                  $ErrorActionPreference='SilentlyContinue'; \
                  $t=Get-ScheduledTask -TaskPath '\\FrankTappo\\' -TaskName 'FrankTappo'; \
                  if ($t -and $t.Triggers.Count -gt 0) { $t.Triggers[0].Enabled }";
    let output = hidden_command("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    let line = text.lines().map(str::trim).find(|line| !line.is_empty())?;
    Some(line.eq_ignore_ascii_case("true"))
}

/// Enables or disables the existing task's logon trigger, keeping the task
/// itself registered: manual launches still hand over through `/run`, and a
/// disabled trigger simply means no launch at login.
///
/// The trigger lives in the task XML (Task Scheduler has no trigger-level
/// enable switch on the command line), so this rewrites the task with
/// `schtasks /create /f`. That needs the already-elevated instance; a limited
/// process gets an error rather than a UAC prompt mid-toggle.
pub fn apply_logon_trigger(enabled: bool) -> Result<(), String> {
    if query_logon_enabled() == Some(enabled) {
        return Ok(());
    }
    if !is_elevated() {
        return Err(String::from(
            "changing launch at login requires the elevated instance",
        ));
    }
    let sid = current_sid().ok_or("cannot read the current user SID")?;
    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
    let executable = executable
        .to_str()
        .ok_or("the executable path is not valid UTF-8")?;
    let path = std::env::temp_dir().join(format!("frank-tappo-task-{}.xml", std::process::id()));
    write_task_xml(&path, &task_xml(executable, &sid, enabled))?;
    let output = hidden_command("schtasks.exe")
        .arg("/create")
        .arg("/tn")
        .arg(task_full_name())
        .arg("/xml")
        .arg(&path)
        .arg("/f")
        .output();
    let _ = std::fs::remove_file(&path);
    let output = output.map_err(|error| error.to_string())?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "schtasks /create exited with {:?}: {}",
            output.status.code(),
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

/// Hands a limited launch over to the scheduled task before this process can
/// build anything: once the window from `tauri.conf.json` exists, WebView2
/// joins its browser process to the shared EBWebView user-data folder, and a
/// launcher that exits mid-handshake has been observed leaving the elevated
/// instance with a live, correctly clipped overlay window that never paints.
///
/// The block must stay inlined into this function: it ends in `process::exit`,
/// and a frame that returns there would be stripped from backtraces.
#[inline(never)]
pub fn handoff_before_windows() {
    // Debug-only escape hatch for `tauri dev`: without it the dev binary rewrites
    // the installed app's scheduled task to point at the debug exe.
    #[cfg(debug_assertions)]
    if std::env::var_os("FRANK_TAPPO_DEV_NO_HANDOFF").is_some() {
        crate::log_line("[elevation] handoff skipped (dev build)");
        return;
    }
    if is_elevated() {
        return;
    }
    let executable = std::env::current_exe().unwrap_or_default();
    if !task_matches(&executable) {
        match create_task(&executable) {
            Ok(()) => crate::log_line("[elevation] registered the silent elevation task"),
            Err(error) => crate::log_line(&format!("[elevation] scheduled task setup failed: {error}")),
        }
    }
    if !task_matches(&executable) {
        crate::log_line(
            "[elevation] staying limited: no matching scheduled task, input from elevated windows will be missed",
        );
        return;
    }
    match run_task() {
        Ok(()) => {
            crate::log_line("[elevation] relaunching through the scheduled task");
            crate::flush_early_log();
            std::process::exit(0);
        }
        Err(error) => crate::log_line(&format!("[elevation] scheduled task launch failed: {error}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SID: &str = "S-1-5-21-3623097615-2234300441-3304291409-1001";

    #[test]
    fn task_xml_carries_the_silent_elevation_contract() {
        let xml = task_xml("C:\\Users\\someone\\Frank Tappo\\frank-tappo.exe", SID, true);
        assert!(xml.contains("<UserId>S-1-5-21-3623097615-2234300441-3304291409-1001</UserId>"));
        assert!(xml.contains("<RunLevel>HighestAvailable</RunLevel>"));
        assert!(xml.contains("<LogonType>InteractiveToken</LogonType>"));
        assert!(xml.contains("<Enabled>true</Enabled>"));
        assert!(xml.contains("<Delay>PT5S</Delay>"));
        assert!(xml.contains("<ExecutionTimeLimit>PT0S</ExecutionTimeLimit>"));
        assert!(xml.contains("<MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>"));
        assert!(xml.contains("<DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>"));
        assert!(xml.contains("<StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>"));
        assert!(xml.contains("\\FrankTappo\\FrankTappo"));
        assert!(xml.contains("C:\\Users\\someone\\Frank Tappo\\frank-tappo.exe"));
    }

    #[test]
    fn disabled_startup_keeps_the_task_but_turns_off_the_logon_trigger() {
        let xml = task_xml("C:\\Frank Tappo\\frank-tappo.exe", SID, false);
        assert!(xml.contains("<Enabled>false</Enabled>"));
        assert!(xml.contains("<Exec>"));
        assert!(xml.contains("<RunLevel>HighestAvailable</RunLevel>"));
    }

    #[test]
    fn task_xml_escapes_the_executable_path() {
        let xml = task_xml("C:\\odd & <name>\\\"quoted\"\\pet.exe", SID, true);
        assert!(xml.contains("C:\\odd &amp; &lt;name&gt;\\&quot;quoted&quot;\\pet.exe"));
        assert!(!xml.contains("<name>"));
    }

    #[test]
    fn unicode_paths_survive_the_xml_skeleton() {
        let xml = task_xml("C:\\Users\\朕\\Desktop\\Frank-Tappo\\frank-tappo.exe", SID, true);
        assert!(xml.contains("C:\\Users\\朕\\Desktop\\Frank-Tappo\\frank-tappo.exe"));
    }
}
