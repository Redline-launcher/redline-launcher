//! Spawning a game process inside a Job Object (no kill-on-close) and
//! stopping it.

use crate::win::process::ProcHandle;
use anyhow::{anyhow, Result};
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, TerminateJobObject,
};
use windows::Win32::System::Threading::{
    CreateProcessW, TerminateProcess, CREATE_UNICODE_ENVIRONMENT, PROCESS_INFORMATION, STARTUPINFOW,
};

#[derive(Clone, Debug, PartialEq)]
pub struct LaunchSpec {
    pub exe_path: String,
    pub args: String,
    pub working_dir: String,
}

pub struct SpawnedGame {
    pub pid: u32,
    pub process: ProcHandle,
    pub job: ProcHandle,
}

/// Builds the command line passed to `CreateProcessW`: the exe is quoted only
/// when its path contains a space, and trimmed args are appended when present.
pub fn build_command_line(exe: &str, args: &str) -> String {
    let exe_part = if exe.contains(' ') {
        format!("\"{exe}\"")
    } else {
        exe.to_string()
    };
    let args = args.trim();
    if args.is_empty() {
        exe_part
    } else {
        format!("{exe_part} {args}")
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Starts the game via `CreateProcessW` and assigns it to a fresh Job Object.
///
/// The job has **no** `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` limit: closing the
/// launcher (or dropping the job handle) never kills the game. The job is only
/// used to terminate the game and its children explicitly on Stop.
pub fn spawn(spec: &LaunchSpec) -> Result<SpawnedGame> {
    let exe = wide(&spec.exe_path);
    let mut cmd = wide(&build_command_line(&spec.exe_path, &spec.args));
    let cwd = wide(&spec.working_dir);
    let si = STARTUPINFOW {
        cb: std::mem::size_of::<STARTUPINFOW>() as u32,
        ..Default::default()
    };
    let mut pi = PROCESS_INFORMATION::default();
    unsafe {
        CreateProcessW(
            PCWSTR(exe.as_ptr()),
            Some(PWSTR(cmd.as_mut_ptr())),
            None,
            None,
            true, // inherit standard handles only
            CREATE_UNICODE_ENVIRONMENT,
            None,
            PCWSTR(cwd.as_ptr()),
            &si,
            &mut pi,
        )
    }
    .map_err(|e| anyhow!("CreateProcessW({}) failed: {e}", spec.exe_path))?;

    // The primary thread handle is not needed once the process exists.
    let _ = unsafe { CloseHandle(pi.hThread) };
    let process = ProcHandle::from_raw(pi.hProcess);

    let job = match unsafe { CreateJobObjectW(None, PCWSTR::null()) } {
        Ok(h) => ProcHandle::from_raw(h),
        Err(e) => {
            // Never leave an untracked game behind.
            let _ = unsafe { TerminateProcess(process.raw(), 1) };
            return Err(anyhow!("CreateJobObjectW failed: {e}"));
        }
    };
    if let Err(e) = unsafe { AssignProcessToJobObject(job.raw(), process.raw()) } {
        let _ = unsafe { TerminateProcess(process.raw(), 1) };
        return Err(anyhow!("AssignProcessToJobObject failed: {e}"));
    }

    Ok(SpawnedGame {
        pid: pi.dwProcessId,
        process,
        job,
    })
}

/// Terminates every process in the game's job (the game and its children).
pub fn stop_launched(spawned_job: &ProcHandle) -> Result<()> {
    unsafe { TerminateJobObject(spawned_job.raw(), 1) }
        .map_err(|e| anyhow!("TerminateJobObject failed: {e}"))
}

/// Terminates a job by its raw handle value without taking ownership (the
/// tracker thread still owns and eventually closes the handle).
pub fn terminate_job_raw(job: isize) -> Result<()> {
    unsafe { TerminateJobObject(HANDLE(job as *mut core::ffi::c_void), 1) }
        .map_err(|e| anyhow!("TerminateJobObject failed: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::win::process::wait_process;

    #[test]
    fn command_line_quotes_exe_only_when_needed() {
        assert_eq!(
            build_command_line(r"C:\Games\My Game\game.exe", "-dx12"),
            r#""C:\Games\My Game\game.exe" -dx12"#
        );
        assert_eq!(
            build_command_line(r"C:\Games\game.exe", ""),
            r"C:\Games\game.exe"
        );
        assert_eq!(
            build_command_line(r"C:\Games\game.exe", "   "),
            r"C:\Games\game.exe"
        );
        assert_eq!(
            build_command_line(r"C:\Games\game.exe", "  -dx12  "),
            r"C:\Games\game.exe -dx12"
        );
        assert_eq!(
            build_command_line(r"D:\Jeux\Été\jeu.exe", "-mode"),
            r"D:\Jeux\Été\jeu.exe -mode"
        );
        assert_eq!(
            build_command_line(r"D:\Jeux\Été d'été\jeu.exe", "-mode"),
            r#""D:\Jeux\Été d'été\jeu.exe" -mode"#
        );
    }

    #[test]
    fn spawn_reports_missing_executable() {
        let spec = LaunchSpec {
            exe_path: r"C:\RedlineDoesNotExist\missing-game.exe".into(),
            args: String::new(),
            working_dir: r"C:\Windows".into(),
        };
        assert!(spawn(&spec).is_err());
    }

    #[test]
    fn spawns_in_a_job_and_stop_launched_terminates_it() {
        let spec = LaunchSpec {
            exe_path: r"C:\Windows\System32\cmd.exe".into(),
            args: r#"/C "ping -n 60 127.0.0.1 >nul""#.into(),
            working_dir: r"C:\Windows".into(),
        };
        let spawned = spawn(&spec).expect("spawn cmd.exe");
        assert!(spawned.pid > 0);
        assert!(!wait_process(&spawned.process, 200), "should still be running");

        stop_launched(&spawned.job).expect("terminate job");
        assert!(
            wait_process(&spawned.process, 5000),
            "job termination should end the process"
        );
        // Dropping the handles afterwards is safe (no kill-on-close).
        drop(spawned);
    }
}
