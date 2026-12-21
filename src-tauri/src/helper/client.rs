//! Client side of the helper named pipe (runs in the unelevated launcher),
//! plus spawning the elevated helper through ShellExecuteExW "runas".

use crate::helper::protocol::{
    read_typed_frame, retry_until, write_frame, HelperOp, HelperRequest, HelperResponse,
};
use anyhow::{anyhow, bail, Result};
use std::os::windows::ffi::OsStrExt;
use std::time::Duration;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, ERROR_CANCELLED, HWND, WIN32_ERROR};
use windows::Win32::UI::Shell::{
    ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS,
    SHELLEXECUTEINFOW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;

pub struct HelperClient {
    pipe_name: String,
    /// Kept so the client can be reconstructed/reconnected with the same secret.
    #[allow(dead_code)]
    token: String,
    pipe: std::fs::File,
    next_id: u64,
}

impl HelperClient {
    /// Opens `\\.\pipe\<pipe_name>`, retrying every 150 ms until `timeout`
    /// elapses (the elevated helper needs a moment to start and create the
    /// pipe), then sends the token line.
    pub fn connect(pipe_name: &str, token: &str, timeout: Duration) -> Result<HelperClient> {
        let path = format!(r"\\.\pipe\{pipe_name}");
        let pipe = retry_until(timeout, || {
            std::fs::OpenOptions::new().read(true).write(true).open(&path)
        })
        .map_err(|e| anyhow!("could not connect to helper pipe {path}: {e}"))?;
        let mut client = HelperClient {
            pipe_name: pipe_name.to_string(),
            token: token.to_string(),
            pipe,
            next_id: 0,
        };
        use std::io::Write;
        client
            .pipe
            .write_all(format!("{token}\n").as_bytes())
            .and_then(|_| client.pipe.flush())
            .map_err(|e| anyhow!("sending helper token failed: {e}"))?;
        Ok(client)
    }

    /// Sends one request (assigning the next id) and waits for its response.
    /// Any I/O or framing failure returns `Err`; the caller should drop the
    /// client so the next operation reconnects.
    pub fn call(&mut self, op: HelperOp, guid: Option<&str>) -> Result<HelperResponse> {
        self.next_id += 1;
        let req = HelperRequest {
            id: self.next_id,
            op,
            guid: guid.map(|g| g.to_string()),
        };
        write_frame(&mut self.pipe, &req, &self.pipe_name)?;
        let resp = read_typed_frame::<_, HelperResponse>(&mut self.pipe)
            .map_err(|e| anyhow!("helper response failed ({}): {e}", self.pipe_name))?;
        if resp.id != req.id {
            bail!(
                "helper response id mismatch on {}: expected {}, got {}",
                self.pipe_name,
                req.id,
                resp.id
            );
        }
        Ok(resp)
    }
}

fn wide_z(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Starts `current_exe --helper --pipe <pipe_name> --token <token>` elevated
/// via the UAC prompt (`runas`), hidden. Fails when the user declines UAC.
pub fn spawn_helper(pipe_name: &str, token: &str) -> Result<()> {
    let exe = std::env::current_exe().map_err(|e| anyhow!("current_exe failed: {e}"))?;
    let exe_wide: Vec<u16> = exe
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let params = wide_z(&format!(
        "--helper --pipe \"{pipe_name}\" --token \"{token}\""
    ));

    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        hwnd: HWND::default(),
        lpVerb: w!("runas"),
        lpFile: PCWSTR(exe_wide.as_ptr()),
        lpParameters: PCWSTR(params.as_ptr()),
        lpDirectory: PCWSTR::null(),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    unsafe { ShellExecuteExW(&mut info) }.map_err(|e| {
        if WIN32_ERROR::from_error(&e) == Some(ERROR_CANCELLED) {
            anyhow!("elevation was declined or cancelled")
        } else {
            anyhow!("could not start the elevated helper: {e}")
        }
    })?;
    // The helper outlives us; close our process handle so it is not leaked.
    if !info.hProcess.is_invalid() {
        unsafe {
            let _ = CloseHandle(info.hProcess);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::helper::server::serve;
    use std::time::Instant;

    #[test]
    fn client_server_round_trip_over_named_pipe() {
        let pipe = format!("redline-test-ok-{}-{}", std::process::id(), rand::random::<u32>());
        let token = "ab".repeat(32);
        let p = pipe.clone();
        let t = token.clone();
        let handle = std::thread::spawn(move || serve(&p, &t));
        let mut client = HelperClient::connect(&pipe, &token, Duration::from_secs(5)).unwrap();

        let resp = client.call(HelperOp::Ping, None).unwrap();
        assert_eq!(resp.id, 1);
        assert!(resp.ok);
        assert_eq!(resp.value, Some(serde_json::json!("pong")));

        let resp2 = client.call(HelperOp::PowerGet, None).unwrap();
        assert_eq!(resp2.id, 2);
        assert!(resp2.ok);
        let guid = resp2.value.unwrap().as_str().unwrap().to_string();
        assert_eq!(guid.len(), 36);

        let bad = client.call(HelperOp::PowerSet, Some("not-a-scheme")).unwrap();
        assert_eq!(bad.id, 3);
        assert!(!bad.ok);
        assert!(bad.error.is_some());

        drop(client);
        let res = handle.join().unwrap();
        assert!(res.is_ok(), "server exited with {res:?}");
    }

    #[test]
    fn connect_times_out_for_missing_pipe() {
        let start = Instant::now();
        let res = HelperClient::connect(
            &format!(
                "redline-test-missing-{}-{}",
                std::process::id(),
                rand::random::<u32>()
            ),
            "token",
            Duration::from_millis(400),
        );
        assert!(res.is_err());
        assert!(start.elapsed() < Duration::from_secs(3));
    }
}
