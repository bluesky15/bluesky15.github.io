//! Session-cookie validation replicating the JS worker's `readSession`
//! (`worker/src/index.js`): cookie `lkb_session=<username>.<expiryMs>.<hex>`
//! where `hex` = HMAC-SHA256(secret, "<username>|<expiryMs>").
//! The secret must be the same `SESSION_SECRET` configured on both workers;
//! the browser sends the host-only onlinelkb.in cookie to either worker.

use hmac::{Hmac, Mac};
use sha2::Sha256;

pub const COOKIE_NAME: &str = "lkb_session";
/// Mirrors the JS worker fallback, used only when SESSION_SECRET is unset
/// (e.g. local `wrangler dev` without a `.dev.vars` entry).
pub const FALLBACK_SECRET: &str = "local-dev-secret";

type HmacSha256 = Hmac<Sha256>;

pub fn hmac_sha256_hex(key: &[u8], msg: &[u8]) -> String {
    let mut mac = HmacSha256::new_from_slice(key).expect("HMAC accepts any key length");
    mac.update(msg);
    mac.finalize()
        .into_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Cookie header -> username when the session is valid and unexpired.
pub fn read_session(cookie_header: Option<&str>, secret: &str, now_millis: u64) -> Option<String> {
    let header = cookie_header?;
    let raw = header
        .split(';')
        .map(str::trim_start)
        .find(|c| c.starts_with(COOKIE_NAME))?;
    let value = raw.strip_prefix(COOKIE_NAME)?.strip_prefix('=')?;

    let parts: Vec<&str> = value.split('.').collect();
    if parts.len() != 3 {
        return None;
    }
    let (user_raw, exp, sig) = (parts[0], parts[1], parts[2]);

    let exp_millis: u64 = exp.parse().ok()?;
    if exp_millis < now_millis {
        return None;
    }

    // JS: decodeURIComponent(userRaw) -- throws on malformed input; we reject.
    let username = percent_decode(user_raw)?;
    let expected = hmac_sha256_hex(secret.as_bytes(), format!("{username}|{exp}").as_bytes());
    if !constant_time_eq(expected.as_bytes(), sig.as_bytes()) {
        return None;
    }
    Some(username)
}

fn percent_decode(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return None;
            }
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b) {
        diff |= x ^ y;
    }
    diff == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    // sig for secret="local-dev-secret", msg="lkbneo|1797687830979"
    // (cross-checked against Python hmac.new(...).hexdigest()).
    const SIG: &str = "1bfb858fc59dbc7bc1cd4cbd5de3cd6eced4a49acbf2c4198aa0e6bdb67630f8";
    const EXP: &str = "1797687830979";

    #[test]
    fn hmac_rfc4231_test_case_1() {
        assert_eq!(
            hmac_sha256_hex(&[0x0b; 20], b"Hi There"),
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
        );
    }

    fn cookie(user: &str) -> String {
        format!("lkb_session={user}.{EXP}.{SIG}")
    }

    #[test]
    fn valid_cookie() {
        assert_eq!(
            read_session(Some(&cookie("lkbneo")), FALLBACK_SECRET, 1_700_000_000_000),
            Some("lkbneo".to_string())
        );
    }

    #[test]
    fn cookie_among_others_and_percent_encoded_user() {
        let header = format!("other=1; {}; x=y", cookie("lkb%6Eeo"));
        assert_eq!(
            read_session(Some(&header), FALLBACK_SECRET, 1_700_000_000_000),
            Some("lkbneo".to_string())
        );
    }

    #[test]
    fn expired_rejected() {
        // now == exp + 1
        assert_eq!(
            read_session(Some(&cookie("lkbneo")), FALLBACK_SECRET, 1_797_687_830_980),
            None
        );
    }

    #[test]
    fn tampered_or_wrong_secret_rejected() {
        let bad = format!("lkb_session=lkbneo.{EXP}.{}", "0".repeat(64));
        assert_eq!(
            read_session(Some(&bad), FALLBACK_SECRET, 1_700_000_000_000),
            None
        );
        assert_eq!(
            read_session(Some(&cookie("lkbneo")), "wrong-secret", 1_700_000_000_000),
            None
        );
    }

    #[test]
    fn malformed_rejected() {
        for header in [
            None,
            Some(""),
            Some("other=1"),
            Some("lkb_session=onlyonepart"),
            Some("lkb_session=a.b.c.d"),
            Some("lkb_session=lkbneo.notanumber.abc"),
            Some("lkb_session=lkb%zz.9999999999999.abc"),
        ] {
            assert_eq!(
                read_session(header, FALLBACK_SECRET, 1_700_000_000_000),
                None,
                "header: {header:?}"
            );
        }
    }
}
