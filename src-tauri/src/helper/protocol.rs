//! Helper protocol: length-prefixed JSON frames, ops dispatch, token compare.
//!
//! Wire format: `u32` little-endian payload length, followed by that many bytes
//! of UTF-8 JSON. The first line the client sends after connecting is the
//! shared secret token, terminated by `\n`.

use crate::win::sysstate::HagsMode;
use anyhow::{bail, Result};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::time::{Duration, Instant};

/// Upper bound for a single frame (requests and responses are tiny).
pub const MAX_FRAME_BYTES: usize = 1024 * 1024;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum HelperOp {
    Ping,
    PowerGet,
    PowerSet,
    MemoryPurge,
    HagsGet,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct HelperRequest {
    pub id: u64,
    pub op: HelperOp,
    #[serde(default)]
    pub guid: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct HelperResponse {
    pub id: u64,
    pub ok: bool,
    #[serde(default)]
    pub value: Option<serde_json::Value>,
    #[serde(default)]
    pub error: Option<String>,
}

/// Encodes a value as `u32 LE length || JSON`.
pub fn encode_frame<T: Serialize>(v: &T) -> Vec<u8> {
    let payload = serde_json::to_vec(v).unwrap_or_else(|_| b"null".to_vec());
    let mut out = Vec::with_capacity(4 + payload.len());
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(&payload);
    out
}

/// Decodes one frame from the start of `buf`. Returns the value and the number
/// of bytes consumed. Fails on a short header, a truncated payload, or bad JSON.
pub fn decode_frame<T: DeserializeOwned>(buf: &[u8]) -> Result<(T, usize)> {
    if buf.len() < 4 {
        bail!("frame too short: {} bytes", buf.len());
    }
    let len = u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]) as usize;
    if len > MAX_FRAME_BYTES {
        bail!("frame too large: {len} bytes");
    }
    if buf.len() < 4 + len {
        bail!("incomplete frame: need {} bytes, have {}", 4 + len, buf.len());
    }
    let value = serde_json::from_slice::<T>(&buf[4..4 + len])?;
    Ok((value, 4 + len))
}

/// Constant-time comparison of the presented token with the expected token.
pub fn tokens_match(presented: &[u8], expected: &[u8]) -> bool {
    let mut diff = (presented.len() ^ expected.len()) as u8;
    for i in 0..expected.len() {
        let p = presented.get(i).copied().unwrap_or(0);
        diff |= p ^ expected[i];
    }
    // Also fold in any bytes beyond expected's length (when presented is longer).
    for &p in presented.iter().skip(expected.len()) {
        diff |= p;
    }
    diff == 0 && presented.len() == expected.len()
}

pub trait HelperOps {
    fn power_get(&self) -> Result<String>;
    fn power_set(&self, guid: &str) -> Result<()>;
    fn memory_purge(&self) -> Result<u64>;
    fn hags_get(&self) -> Result<String>;
}

pub fn hags_mode_name(mode: HagsMode) -> &'static str {
    match mode {
        HagsMode::Enabled => "enabled",
        HagsMode::Disabled => "disabled",
        HagsMode::Unknown => "unknown",
    }
}

/// Runs one request against `ops`, turning errors into `ok: false` responses.
pub fn dispatch(req: &HelperRequest, ops: &dyn HelperOps) -> HelperResponse {
    let outcome: Result<Option<serde_json::Value>> = match req.op {
        HelperOp::Ping => Ok(Some(serde_json::json!("pong"))),
        HelperOp::PowerGet => ops.power_get().map(|g| Some(serde_json::json!(g))),
        HelperOp::PowerSet => match req.guid.as_deref() {
            Some(guid) if !guid.trim().is_empty() => ops.power_set(guid).map(|_| None),
            _ => Err(anyhow::anyhow!("missing guid")),
        },
        HelperOp::MemoryPurge => ops.memory_purge().map(|n| Some(serde_json::json!(n))),
        HelperOp::HagsGet => ops.hags_get().map(|s| Some(serde_json::json!(s))),
    };
    match outcome {
        Ok(value) => HelperResponse {
            id: req.id,
            ok: true,
            value,
            error: None,
        },
        Err(e) => HelperResponse {
            id: req.id,
            ok: false,
            value: None,
            error: Some(format!("{e:#}")),
        },
    }
}

/// Real ops backed by the Win32 wrappers. Runs inside the elevated helper.
pub struct WinHelperOps;

impl HelperOps for WinHelperOps {
    fn power_get(&self) -> Result<String> {
        crate::win::power::active_plan_guid()
    }
    fn power_set(&self, guid: &str) -> Result<()> {
        crate::win::power::set_active_plan(guid)
    }
    fn memory_purge(&self) -> Result<u64> {
        crate::win::memory::purge_standby_list()
    }
    fn hags_get(&self) -> Result<String> {
        Ok(hags_mode_name(crate::win::sysstate::hags_mode()).to_string())
    }
}

/// Reads exactly `buf.len()` bytes from `r`. Returns `Ok(false)` on a clean EOF
/// before any byte of this frame was read.
pub(crate) fn read_exact_or_eof<R: Read>(r: &mut R, buf: &mut [u8]) -> Result<bool> {
    let mut filled = 0usize;
    while filled < buf.len() {
        match r.read(&mut buf[filled..]) {
            Ok(0) => {
                if filled == 0 {
                    return Ok(false);
                }
                bail!("unexpected EOF mid-frame ({filled} of {} bytes)", buf.len());
            }
            Ok(n) => filled += n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(anyhow::anyhow!("pipe read failed: {e}")),
        }
    }
    Ok(true)
}

/// Reads one length-prefixed frame from `r`. Returns `Ok(None)` on clean EOF.
pub(crate) fn read_frame<R: Read>(r: &mut R) -> Result<Option<Vec<u8>>> {
    let mut header = [0u8; 4];
    if !read_exact_or_eof(r, &mut header)? {
        return Ok(None);
    }
    let len = u32::from_le_bytes(header) as usize;
    if len > MAX_FRAME_BYTES {
        bail!("frame too large: {len} bytes");
    }
    let mut body = vec![0u8; len];
    if !read_exact_or_eof(r, &mut body)? {
        bail!("unexpected EOF in frame body");
    }
    let mut frame = Vec::with_capacity(4 + len);
    frame.extend_from_slice(&header);
    frame.extend_from_slice(&body);
    Ok(Some(frame))
}

/// Reads one frame and decodes it as `T`.
pub(crate) fn read_typed_frame<R: Read, T: DeserializeOwned>(r: &mut R) -> Result<T> {
    match read_frame(r)? {
        Some(frame) => Ok(decode_frame::<T>(&frame)?.0),
        None => bail!("helper closed the pipe"),
    }
}

/// Writes one frame built from `v`. `label` is only used in error messages.
pub(crate) fn write_frame<W: std::io::Write, T: Serialize>(
    w: &mut W,
    v: &T,
    label: &str,
) -> Result<()> {
    let frame = encode_frame(v);
    w.write_all(&frame)
        .and_then(|_| w.flush())
        .map_err(|e| anyhow::anyhow!("pipe write failed ({label}): {e}"))
}

/// Waits until the deadline while polling a blocking condition every 150 ms.
pub(crate) fn retry_until<T>(
    timeout: Duration,
    mut attempt: impl FnMut() -> std::io::Result<T>,
) -> std::io::Result<T> {
    let deadline = Instant::now() + timeout;
    loop {
        match attempt() {
            Ok(v) => return Ok(v),
            Err(e) => {
                if Instant::now() >= deadline {
                    return Err(e);
                }
                std::thread::sleep(Duration::from_millis(150));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_round_trip_and_incomplete_buffer_rejected() {
        let req = HelperRequest {
            id: 7,
            op: HelperOp::PowerSet,
            guid: Some("381b4222-f694-41f0-9685-ff5bb260df2e".into()),
        };
        let bytes = encode_frame(&req);
        let len = u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize;
        assert_eq!(bytes.len(), 4 + len);
        let (decoded, used) = decode_frame::<HelperRequest>(&bytes).unwrap();
        assert_eq!(decoded, req);
        assert_eq!(used, bytes.len());
        assert!(decode_frame::<HelperRequest>(&bytes[..bytes.len() - 2]).is_err());
        assert!(decode_frame::<HelperRequest>(&bytes[..2]).is_err());

        let resp = HelperResponse {
            id: 7,
            ok: true,
            value: Some(serde_json::json!("pong")),
            error: None,
        };
        let bytes = encode_frame(&resp);
        let (decoded, used) = decode_frame::<HelperResponse>(&bytes).unwrap();
        assert_eq!(decoded, resp);
        assert_eq!(used, bytes.len());
    }

    struct MockOps;

    impl HelperOps for MockOps {
        fn power_get(&self) -> Result<String> {
            Ok("381b4222-f694-41f0-9685-ff5bb260df2e".to_string())
        }
        fn power_set(&self, guid: &str) -> Result<()> {
            if guid == "381b4222-f694-41f0-9685-ff5bb260df2e" {
                Ok(())
            } else {
                Err(anyhow::anyhow!("unknown scheme"))
            }
        }
        fn memory_purge(&self) -> Result<u64> {
            Ok(1234)
        }
        fn hags_get(&self) -> Result<String> {
            Ok("enabled".to_string())
        }
    }

    fn req(id: u64, op: HelperOp, guid: Option<&str>) -> HelperRequest {
        HelperRequest {
            id,
            op,
            guid: guid.map(|s| s.to_string()),
        }
    }

    #[test]
    fn dispatch_maps_each_op_with_mock_ops() {
        let ping = dispatch(&req(1, HelperOp::Ping, None), &MockOps);
        assert_eq!(ping.id, 1);
        assert!(ping.ok);
        assert_eq!(ping.value, Some(serde_json::json!("pong")));
        assert!(ping.error.is_none());

        let get = dispatch(&req(2, HelperOp::PowerGet, None), &MockOps);
        assert!(get.ok);
        assert_eq!(
            get.value,
            Some(serde_json::json!("381b4222-f694-41f0-9685-ff5bb260df2e"))
        );

        let missing = dispatch(&req(3, HelperOp::PowerSet, None), &MockOps);
        assert!(!missing.ok);
        assert_eq!(missing.id, 3);
        let err = missing.error.unwrap_or_default();
        assert!(err.to_ascii_lowercase().contains("guid"), "got {err}");

        let set = dispatch(
            &req(4, HelperOp::PowerSet, Some("381b4222-f694-41f0-9685-ff5bb260df2e")),
            &MockOps,
        );
        assert!(set.ok);

        let purge = dispatch(&req(5, HelperOp::MemoryPurge, None), &MockOps);
        assert!(purge.ok);
        assert_eq!(purge.value, Some(serde_json::json!(1234)));

        let hags = dispatch(&req(6, HelperOp::HagsGet, None), &MockOps);
        assert!(hags.ok);
        assert_eq!(hags.value, Some(serde_json::json!("enabled")));
    }

    #[test]
    fn dispatch_turns_op_errors_into_failed_response() {
        let resp = dispatch(&req(9, HelperOp::PowerSet, Some("nope")), &MockOps);
        assert!(!resp.ok);
        assert_eq!(resp.id, 9);
        assert!(resp.value.is_none());
        assert!(resp.error.unwrap_or_default().contains("unknown scheme"));
    }

    #[test]
    fn tokens_match_is_length_and_content_sensitive() {
        assert!(tokens_match(b"correct-horse", b"correct-horse"));
        assert!(!tokens_match(b"correct-horse", b"correct-horsf"));
        assert!(!tokens_match(b"correct-horse", b"correct-horse "));
        assert!(!tokens_match(b"short", b"longer-token"));
        assert!(!tokens_match(b"", b"x"));
        assert!(tokens_match(b"", b""));
    }

    #[test]
    fn hags_mode_names_are_stable() {
        assert_eq!(hags_mode_name(HagsMode::Enabled), "enabled");
        assert_eq!(hags_mode_name(HagsMode::Disabled), "disabled");
        assert_eq!(hags_mode_name(HagsMode::Unknown), "unknown");
    }

    #[test]
    fn wire_format_is_snake_case() {
        let s = serde_json::to_string(&req(1, HelperOp::PowerGet, None)).unwrap();
        assert!(s.contains("\"power_get\""), "got {s}");
        let back: HelperRequest = serde_json::from_str(r#"{"id":3,"op":"memory_purge"}"#).unwrap();
        assert_eq!(back.op, HelperOp::MemoryPurge);
        assert!(back.guid.is_none());
    }

    #[test]
    fn write_then_read_frame_round_trips_and_eof_is_none() {
        let mut buf: Vec<u8> = Vec::new();
        let resp = HelperResponse {
            id: 11,
            ok: false,
            value: None,
            error: Some("missing guid".into()),
        };
        write_frame(&mut buf, &resp, "test").unwrap();
        let mut cursor = std::io::Cursor::new(buf);
        let back: HelperResponse = read_typed_frame(&mut cursor).unwrap();
        assert_eq!(back, resp);
        assert!(read_frame(&mut cursor).unwrap().is_none());
    }
}
