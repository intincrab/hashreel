//! A reel's source lives in the URL fragment, which browsers never send to a
//! server. Format: `1` + base64url(raw DEFLATE(utf-8 source)), no padding.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;

const VERSION: char = '1';

/// Largest source a link may inflate to. Guards against deflate bombs.
pub const MAX_SOURCE_BYTES: usize = 256 * 1024;

pub fn encode(source: &str) -> String {
    fragment_of_payload(&pack(source)).expect("pack writes the version byte")
}

/// The binary form carried by source grain: a version byte, then raw DEFLATE.
pub fn pack(source: &str) -> Vec<u8> {
    let mut out = vec![VERSION as u8 - b'0'];
    out.extend(miniz_oxide::deflate::compress_to_vec(source.as_bytes(), 10));
    out
}

pub fn unpack(payload: &[u8]) -> Result<String, String> {
    let damaged = || "The recovered source is damaged.".to_string();
    match payload.split_first() {
        Some((1, packed)) => {
            let raw = miniz_oxide::inflate::decompress_to_vec_with_limit(packed, MAX_SOURCE_BYTES)
                .map_err(|_| damaged())?;
            String::from_utf8(raw).map_err(|_| damaged())
        }
        _ => Err("The recovered source uses an unknown format version.".into()),
    }
}

/// The link fragment for a packed payload.
pub fn fragment_of_payload(payload: &[u8]) -> Option<String> {
    let (&version, packed) = payload.split_first()?;
    (version == 1).then(|| format!("{VERSION}{}", URL_SAFE_NO_PAD.encode(packed)))
}

/// Accepts a whole link, a `#fragment` or the bare fragment.
pub fn decode(link: &str) -> Result<String, String> {
    let fragment = fragment_of(link);
    let Some(body) = fragment.strip_prefix(VERSION) else {
        return Err(if fragment.is_empty() {
            "This link has no reel in it (nothing after the #).".into()
        } else {
            "This link was made by a newer or unknown version of hashreel.".into()
        });
    };
    let damaged =
        || "This link is damaged — part of it was probably cut off when it was copied.".to_string();
    let packed = URL_SAFE_NO_PAD
        .decode(body.trim_end_matches('='))
        .map_err(|_| damaged())?;
    let raw = miniz_oxide::inflate::decompress_to_vec_with_limit(&packed, MAX_SOURCE_BYTES)
        .map_err(|_| damaged())?;
    String::from_utf8(raw).map_err(|_| damaged())
}

/// The part of a link after `#`, or the input itself when it has none.
pub fn fragment_of(link: &str) -> &str {
    let link = link.trim();
    match link.find('#') {
        Some(i) => &link[i + 1..],
        None => link,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        let src = "video(1080, 1080, 30, 6);\nbackground(\"#0e0d0c\"); // ünïcode ✓";
        let enc = encode(src);
        assert!(enc.starts_with('1'));
        assert!(!enc.contains(['+', '/', '=']));
        assert_eq!(decode(&enc).unwrap(), src);
        assert_eq!(decode(&format!("https://x.test/#{enc}")).unwrap(), src);
    }

    #[test]
    fn reads_links_made_by_the_browser() {
        // Made by CompressionStream('deflate-raw').
        let browser = "1K8tMSc3XMDSwMNBRgJDGBjoKZprWCvr6ChmZAA";
        assert_eq!(decode(browser).unwrap(), "video(1080, 1080, 30, 6); // hi");
    }

    #[test]
    fn packs_like_links() {
        let src = "video(64, 64, 30, 1); // packed";
        let payload = pack(src);
        assert_eq!(fragment_of_payload(&payload).unwrap(), encode(src));
        assert_eq!(unpack(&payload).unwrap(), src);
    }

    #[test]
    fn rejects_damage() {
        let enc = encode("video(100, 100, 30, 1);");
        assert!(decode(&enc[..enc.len() / 2]).is_err());
        assert!(decode("2abc").is_err());
        assert!(decode("https://x.test/").is_err());
    }
}
