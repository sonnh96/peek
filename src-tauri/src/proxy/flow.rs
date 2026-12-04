//! Captured flows: compact summaries for the list + full messages for the detail view.

use std::collections::BTreeMap;

use base64::Engine;
use bytes::Bytes;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};

pub const MAX_FLOWS: usize = 20_000;
/// Bodies above this size are kept truncated in memory (still forwarded in full).
pub const MAX_STORED_BODY: usize = 16 * 1024 * 1024;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FlowSummary {
    pub id: u64,
    /// "http" | "tunnel" | "ws"
    pub kind: &'static str,
    pub method: String,
    pub url: String,
    pub host: String,
    pub path: String,
    pub status: Option<u16>,
    /// "pending" | "paused" | "done" | "error"
    pub state: &'static str,
    /// "request" | "response" while paused at a breakpoint
    pub paused: Option<&'static str>,
    pub content_type: Option<String>,
    pub req_size: u64,
    pub res_size: u64,
    pub started_at: u64,
    pub duration_ms: Option<u64>,
    pub error: Option<String>,
    pub mocked: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Message {
    pub headers: Vec<(String, String)>,
    pub body: Bytes,
    pub note: Option<String>,
}

pub struct Flow {
    pub summary: FlowSummary,
    pub request: Message,
    pub response: Option<Message>,
}

#[derive(Default)]
pub struct FlowStore {
    flows: Mutex<BTreeMap<u64, Flow>>,
}

impl FlowStore {
    pub fn insert(&self, flow: Flow) {
        let mut g = self.flows.lock();
        g.insert(flow.summary.id, flow);
        while g.len() > MAX_FLOWS {
            g.pop_first();
        }
    }
    pub fn update<R>(&self, id: u64, f: impl FnOnce(&mut Flow) -> R) -> Option<R> {
        self.flows.lock().get_mut(&id).map(f)
    }
    pub fn with<R>(&self, id: u64, f: impl FnOnce(&Flow) -> R) -> Option<R> {
        self.flows.lock().get(&id).map(f)
    }
    pub fn summaries(&self) -> Vec<FlowSummary> {
        self.flows.lock().values().map(|f| f.summary.clone()).collect()
    }
    pub fn clear(&self) {
        self.flows.lock().clear();
    }
}

pub fn clamp_body(b: &Bytes) -> (Bytes, Option<String>) {
    if b.len() > MAX_STORED_BODY {
        (
            b.slice(..MAX_STORED_BODY),
            {
                let (n, m) = (b.len(), MAX_STORED_BODY);
                Some(crate::tr!("Body is {n} bytes — only the first {m} bytes are stored", "Body {n} bytes — chỉ lưu {m} bytes đầu"))
            },
        )
    } else {
        (b.clone(), None)
    }
}

// ---------------------------------------------------------------- detail view

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FlowDetail {
    pub summary: FlowSummary,
    pub request: MessageView,
    pub response: Option<MessageView>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageView {
    pub headers: Vec<(String, String)>,
    pub body: BodyView,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BodyView {
    /// "empty" | "text" | "image" | "binary"
    pub kind: &'static str,
    pub text: Option<String>,
    pub data_url: Option<String>,
    pub size: usize,
    pub decoded_size: usize,
    pub note: Option<String>,
}

const MAX_TEXT_VIEW: usize = 4 * 1024 * 1024;

pub fn header<'a>(h: &'a [(String, String)], name: &str) -> Option<&'a str> {
    h.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
}

pub fn message_view(m: &Message) -> MessageView {
    MessageView { headers: m.headers.clone(), body: body_view(&m.headers, &m.body, m.note.clone()) }
}

pub fn body_view(headers: &[(String, String)], raw: &Bytes, mut note: Option<String>) -> BodyView {
    let size = raw.len();
    let (body, dec_note) = decode_body(headers, raw);
    if dec_note.is_some() {
        note = dec_note;
    }
    let decoded_size = body.len();
    if body.is_empty() {
        return BodyView { kind: "empty", text: None, data_url: None, size, decoded_size, note };
    }
    let ct = header(headers, "content-type").unwrap_or("").to_ascii_lowercase();
    if ct.starts_with("image/") && !ct.contains("svg") && body.len() <= 8 * 1024 * 1024 {
        let mime = ct.split(';').next().unwrap_or("image/png").trim();
        let data = base64::engine::general_purpose::STANDARD.encode(&body);
        return BodyView {
            kind: "image",
            text: None,
            data_url: Some(format!("data:{mime};base64,{data}")),
            size,
            decoded_size,
            note,
        };
    }
    let textual = is_textual(&ct);
    let utf8 = std::str::from_utf8(&body).is_ok();
    if textual || utf8 {
        let slice = &body[..body.len().min(MAX_TEXT_VIEW)];
        if body.len() > MAX_TEXT_VIEW {
            let mb = MAX_TEXT_VIEW / 1024 / 1024;
            note = Some(crate::tr!("Showing the first {mb} MB only", "Chỉ hiển thị {mb} MB đầu"));
        }
        return BodyView {
            kind: "text",
            text: Some(String::from_utf8_lossy(slice).into_owned()),
            data_url: None,
            size,
            decoded_size,
            note,
        };
    }
    BodyView { kind: "binary", text: Some(hexdump(&body[..body.len().min(4096)])), data_url: None, size, decoded_size, note }
}

fn is_textual(ct: &str) -> bool {
    ct.starts_with("text/")
        || ["json", "xml", "javascript", "x-www-form-urlencoded", "graphql", "yaml", "svg"]
            .iter()
            .any(|k| ct.contains(k))
}

/// Undo Content-Encoding (gzip / deflate / br). Returns raw body on failure.
pub fn decode_body(headers: &[(String, String)], raw: &Bytes) -> (Bytes, Option<String>) {
    use std::io::Read;
    let Some(enc) = header(headers, "content-encoding") else { return (raw.clone(), None) };
    let enc = enc.trim().to_ascii_lowercase();
    if raw.is_empty() || enc == "identity" {
        return (raw.clone(), None);
    }
    let mut out = Vec::new();
    let ok = match enc.as_str() {
        "gzip" | "x-gzip" => flate2::read::MultiGzDecoder::new(&raw[..]).read_to_end(&mut out).is_ok(),
        "deflate" => {
            flate2::read::ZlibDecoder::new(&raw[..]).read_to_end(&mut out).is_ok() || {
                out.clear();
                flate2::read::DeflateDecoder::new(&raw[..]).read_to_end(&mut out).is_ok()
            }
        }
        "br" => brotli::Decompressor::new(&raw[..], 4096).read_to_end(&mut out).is_ok(),
        _ => return (raw.clone(), Some(crate::tr!("Cannot decode encoding '{enc}'", "Không giải nén được encoding '{enc}'"))),
    };
    if ok { (Bytes::from(out), None) } else { (raw.clone(), Some(crate::tr!("Failed to decompress {enc}", "Giải nén {enc} thất bại"))) }
}

fn hexdump(b: &[u8]) -> String {
    let mut s = String::new();
    for (i, chunk) in b.chunks(16).enumerate() {
        s.push_str(&format!("{:08x}  ", i * 16));
        for j in 0..16 {
            match chunk.get(j) {
                Some(x) => s.push_str(&format!("{x:02x} ")),
                None => s.push_str("   "),
            }
        }
        s.push(' ');
        for &c in chunk {
            s.push(if (0x20..0x7f).contains(&c) { c as char } else { '.' });
        }
        s.push('\n');
    }
    s
}

/// Edits coming back from the UI (breakpoint continue / edit & repeat).
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditedMessage {
    pub method: Option<String>,
    pub url: Option<String>,
    pub status: Option<u16>,
    pub headers: Vec<(String, String)>,
    /// None = keep original body bytes.
    pub body: Option<String>,
}
