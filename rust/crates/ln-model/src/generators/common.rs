use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static UUID_COUNTER: AtomicU64 = AtomicU64::new(1);

/// Escapes all 5 standard XML characters (`&`, `<`, `>`, `"`, `'`) for safe text/attribute embedding.
pub fn escape_xml_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Wraps text in a CDATA section while safely splitting any embedded `]]>` sequence.
pub fn wrap_cdata(s: &str) -> String {
    format!("<![CDATA[{}]]>", s.replace("]]>", "]]]]><![CDATA[>"))
}

/// Encodes arbitrary bytes into standard RFC 4648 Base64.
pub fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// Generates a lowercase RFC-4122 version 4 UUID string.
pub fn generate_uuid_v4() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x1234_5678_9abc_def0);
    let seq = UUID_COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id() as u64;
    let hi = splitmix64(nanos ^ seq.wrapping_mul(0x517c_c1b7_2722_0a95) ^ (pid << 16));
    let lo = splitmix64(hi ^ seq.wrapping_add(0x9e37_79b9_7f4a_7c15));
    let mut bytes = [0u8; 16];
    bytes[..8].copy_from_slice(&hi.to_le_bytes());
    bytes[8..].copy_from_slice(&lo.to_le_bytes());
    bytes[6] = (bytes[6] & 0x0F) | 0x40; // version 4
    bytes[8] = (bytes[8] & 0x3F) | 0x80; // variant RFC 4122
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        bytes[0], bytes[1], bytes[2], bytes[3],
        bytes[4], bytes[5],
        bytes[6], bytes[7],
        bytes[8], bytes[9],
        bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15]
    )
}

fn render_version_block(tag: &str, created_time: Option<&str>, modified_by: &str, created_by: &str) -> String {
    let now_iso = escape_xml_text(created_time.unwrap_or("1970-01-01T00:00:00Z"));
    let mod_tag = opt_text_tag("modifiedBy", (!modified_by.is_empty()).then_some(modified_by));
    let cre_tag = opt_text_tag("createdBy", (!created_by.is_empty()).then_some(created_by));
    format!(
        "<{tag}><ObjectID/><classID/><checkInLabel/><documentation/><isExpired>no</isExpired><isCheckedOutParallel>no</isCheckedOutParallel><isCheckedOut>no</isCheckedOut><modificationDateTime>{now_iso}</modificationDateTime>{mod_tag}<creationDateTime>{now_iso}</creationDateTime>{cre_tag}</{tag}>"
    )
}

/// Renders a canonical `<Version>...</Version>` block matching `tde_schema_0640.json`.
pub fn render_version_xml(created_time: Option<&str>, modified_by: &str, created_by: &str) -> String {
    render_version_block("Version", created_time, modified_by, created_by)
}

/// Renders a canonical `<sourceVersion>...</sourceVersion>` block matching `tde_schema_0640.json`.
pub fn render_source_version_xml(created_time: Option<&str>, modified_by: &str, created_by: &str) -> String {
    render_version_block("sourceVersion", created_time, modified_by, created_by)
}

/// Renders `<tag>escaped</tag>` when `Some(non_empty)`, or `<tag/>` otherwise.
pub fn opt_text_tag(tag: &str, val: Option<&str>) -> String {
    match val {
        Some(v) if !v.is_empty() => format!("<{tag}>{}</{tag}>", escape_xml_text(v)),
        _ => format!("<{tag}/>"),
    }
}
