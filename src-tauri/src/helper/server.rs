//! Named-pipe server that runs inside the elevated helper process.
//!
//! Lifecycle: create one pipe instance, wait for a client, require the shared
//! token line, then serve request/response frames until the client disconnects.
//! A watchdog thread exits the process after 15 minutes without activity.

use crate::helper::protocol::{
    decode_frame, dispatch, read_frame, tokens_match, write_frame, HelperRequest, HelperResponse,
    WinHelperOps,
};
use anyhow::{anyhow, bail, Result};
use std::fs::File;
use std::io::Read;
use std::os::windows::io::FromRawHandle;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    CloseHandle, LocalFree, ERROR_PIPE_CONNECTED, HANDLE, HLOCAL, INVALID_HANDLE_VALUE, WIN32_ERROR,
};
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::{
    GetTokenInformation, TokenUser, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY,
    TOKEN_USER,
};
use windows::Win32::Storage::FileSystem::PIPE_ACCESS_DUPLEX;
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_TYPE_BYTE, PIPE_WAIT,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

/// Idle time after which the helper exits by itself.
const IDLE_TIMEOUT: Duration = Duration::from_secs(15 * 60);
const MAX_TOKEN_LINE: usize = 256;
const PIPE_BUFFER: u32 = 64 * 1024;

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn wide_z(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// SID string (`S-1-5-21-...`) of the user running this process.
fn current_user_sid() -> Option<String> {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).ok()?;
        let mut needed: u32 = 0;
        let _ = GetTokenInformation(token, TokenUser, None, 0, &mut needed);
        if needed == 0 {
            let _ = CloseHandle(token);
            return None;
        }
        let mut buf = vec![0u8; needed as usize];
        let ok = GetTokenInformation(
            token,
            TokenUser,
            Some(buf.as_mut_ptr() as *mut core::ffi::c_void),
            needed,
            &mut needed,
        )
        .is_ok();
        let _ = CloseHandle(token);
        if !ok {
            return None;
        }
        let user = &*(buf.as_ptr() as *const TOKEN_USER);
        let mut raw: PWSTR = PWSTR::null();
        ConvertSidToStringSidW(user.User.Sid, &mut raw).ok()?;
        let sid: Option<String> = if raw.is_null() {
            None
        } else {
            PCWSTR(raw.0).to_string().ok()
        };
        if !raw.is_null() {
            LocalFree(Some(HLOCAL(raw.0 as *mut core::ffi::c_void)));
        }
        sid.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
    }
}

/// Security descriptor that lets only SYSTEM, Administrators, and the current
/// user connect to the pipe. Returns `None` when it cannot be built, in which
/// case the pipe falls back to the process default descriptor.
fn pipe_security_descriptor() -> Option<PSECURITY_DESCRIPTOR> {
    let sddl = match current_user_sid() {
        Some(sid) => format!("D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;GA;;;{sid})"),
        None => return None,
    };
    let wide = wide_z(&sddl);
    let mut psd = PSECURITY_DESCRIPTOR::default();
    let ok = unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            PCWSTR(wide.as_ptr()),
            SDDL_REVISION_1,
            &mut psd,
            None,
        )
    }
    .is_ok();
    if ok && !psd.0.is_null() {
        Some(psd)
    } else {
        None
    }
}

fn read_token_line(file: &mut File) -> Result<Option<Vec<u8>>> {
    let mut line = Vec::new();
    let mut byte = [0u8; 1];
    loop {
        match file.read(&mut byte) {
            Ok(0) => return Ok(None),
            Ok(_) => {
                if byte[0] == b'\n' {
                    return Ok(Some(line));
                }
                if byte[0] != b'\r' {
                    line.push(byte[0]);
                }
                if line.len() > MAX_TOKEN_LINE {
                    bail!("token line too long");
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(anyhow!("reading token: {e}")),
        }
    }
}

/// Creates the pipe, authenticates the client, and serves frames until the
/// client disconnects (Ok) or the protocol is violated (Err).
pub fn serve(pipe_name: &str, token: &str) -> Result<()> {
    let pipe_path = format!(r"\\.\pipe\{pipe_name}");
    let wide = wide_z(&pipe_path);

    let sd = pipe_security_descriptor();
    let sa = sd.as_ref().map(|psd| SECURITY_ATTRIBUTES {
        nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: psd.0,
        bInheritHandle: false.into(),
    });

    let handle = unsafe {
        CreateNamedPipeW(
            PCWSTR(wide.as_ptr()),
            PIPE_ACCESS_DUPLEX,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
            1,
            PIPE_BUFFER,
            PIPE_BUFFER,
            0,
            sa.as_ref().map(|s| s as *const SECURITY_ATTRIBUTES),
        )
    };
    if let Some(psd) = sd {
        unsafe {
            LocalFree(Some(HLOCAL(psd.0)));
        }
    }
    if handle == INVALID_HANDLE_VALUE || handle.is_invalid() {
        bail!(
            "CreateNamedPipeW({pipe_path}) failed: {}",
            std::io::Error::last_os_error()
        );
    }

    // Wait for the client to connect. A client that connected between
    // CreateNamedPipeW and ConnectNamedPipe reports ERROR_PIPE_CONNECTED.
    match unsafe { ConnectNamedPipe(handle, None) } {
        Ok(()) => {}
        Err(e) if WIN32_ERROR::from_error(&e) == Some(ERROR_PIPE_CONNECTED) => {}
        Err(e) => {
            unsafe {
                let _ = CloseHandle(handle);
            }
            bail!("ConnectNamedPipe failed: {e}");
        }
    }

    // Take ownership of the handle as a std File so reads/writes use std io.
    let mut file = unsafe { File::from_raw_handle(handle.0 as std::os::windows::io::RawHandle) };

    let presented = match read_token_line(&mut file)? {
        Some(line) => line,
        None => return Ok(()),
    };
    if !tokens_match(&presented, token.as_bytes()) {
        bail!("helper token mismatch");
    }

    let last_activity = Arc::new(AtomicU64::new(now_secs()));
    {
        let last_activity = Arc::clone(&last_activity);
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_secs(30));
            let idle = now_secs().saturating_sub(last_activity.load(Ordering::Relaxed));
            if idle >= IDLE_TIMEOUT.as_secs() {
                std::process::exit(0);
            }
        });
    }

    let ops = WinHelperOps;
    loop {
        let frame = match read_frame(&mut file)? {
            Some(f) => f,
            None => return Ok(()),
        };
        let req: HelperRequest = match decode_frame::<HelperRequest>(&frame) {
            Ok((r, _)) => r,
            Err(e) => {
                // A malformed frame is a protocol error; tell the client, drop it.
                let _ = write_frame(
                    &mut file,
                    &HelperResponse {
                        id: 0,
                        ok: false,
                        value: None,
                        error: Some(format!("bad request: {e}")),
                    },
                    "bad-request",
                );
                return Err(anyhow!("malformed helper request: {e}"));
            }
        };
        let resp = dispatch(&req, &ops);
        write_frame(&mut file, &resp, "response")?;
        last_activity.store(now_secs(), Ordering::Relaxed);
    }
}

/// Entry point for `redline.exe --helper --pipe <name> --token <token>`.
/// Never returns: exits 0 on clean disconnect, 1 on error.
pub fn run_helper(pipe_name: &str, token: &str) -> ! {
    match serve(pipe_name, token) {
        Ok(()) => std::process::exit(0),
        Err(e) => {
            eprintln!("redline helper: {e:#}");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::helper::client::HelperClient;
    use crate::helper::protocol::HelperOp;

    #[test]
    fn serve_rejects_a_wrong_token() {
        let pipe = format!("redline-test-bad-{}-{}", std::process::id(), rand::random::<u32>());
        let p = pipe.clone();
        let handle = std::thread::spawn(move || serve(&p, "the-right-token"));
        let mut client =
            HelperClient::connect(&pipe, "the-wrong-token", Duration::from_secs(5)).unwrap();
        assert!(client.call(HelperOp::Ping, None).is_err());
        let res = handle.join().unwrap();
        assert!(res.is_err());
    }
}
