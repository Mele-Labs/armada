//! Authenticator codes, RFC 6238: six digits of HMAC-SHA1 over the 30-second step since the epoch,
//! keyed by the account's seed. The seed is base32 (RFC 4648), as an authenticator app is given it.

use hmac::{Hmac, Mac};
use sha1::Sha1;

const STEP_SECONDS: u64 = 30;
const DIGITS: u32 = 6;

/// The seed's bytes, from its base32: case, spaces and `=` padding are ignored. `None` where a
/// character is not base32, so a mistyped seed is said rather than making wrong codes.
pub fn seed(base32: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let (mut buffer, mut bits) = (0u32, 0u32);
    for character in base32.chars().filter(|c| !c.is_whitespace() && *c != '=' && *c != '-') {
        let value = match character.to_ascii_uppercase() {
            letter @ 'A'..='Z' => letter as u32 - 'A' as u32,
            digit @ '2'..='7' => digit as u32 - '2' as u32 + 26,
            _ => return None,
        };
        buffer = (buffer << 5) | value;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            bytes.push((buffer >> bits) as u8);
            buffer &= (1 << bits) - 1;
        }
    }
    (!bytes.is_empty()).then_some(bytes)
}

/// The code for `seconds` since the epoch, six digits with leading zeros.
pub fn code(seed: &[u8], seconds: u64) -> String {
    code_of(seed, seconds / STEP_SECONDS, DIGITS)
}

fn code_of(seed: &[u8], counter: u64, digits: u32) -> String {
    let mut mac = Hmac::<Sha1>::new_from_slice(seed).expect("HMAC takes a key of any length");
    mac.update(&counter.to_be_bytes());
    let digest = mac.finalize().into_bytes();
    let at = usize::from(digest[digest.len() - 1] & 0x0f);
    let truncated = u32::from_be_bytes([digest[at] & 0x7f, digest[at + 1], digest[at + 2], digest[at + 3]]);
    format!("{:0width$}", truncated % 10u32.pow(digits), width = digits as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// RFC 6238, Appendix B: the SHA-1 seed is the ASCII "12345678901234567890", and the vectors
    /// are eight digits.
    const RFC_SEED: &[u8] = b"12345678901234567890";

    #[test]
    fn codes_match_the_rfc_6238_vectors() {
        for (seconds, expected) in [
            (59u64, "94287082"),
            (1_111_111_109, "07081804"),
            (1_111_111_111, "14050471"),
            (1_234_567_890, "89005924"),
            (2_000_000_000, "69279037"),
            (20_000_000_000, "65353130"),
        ] {
            assert_eq!(code_of(RFC_SEED, seconds / STEP_SECONDS, 8), expected, "at {seconds}");
        }
    }

    #[test]
    fn six_digit_codes_are_the_last_six_of_the_rfc_vectors() {
        assert_eq!(code(RFC_SEED, 59), "287082");
        assert_eq!(code(RFC_SEED, 1_111_111_109), "081804");
    }

    #[test]
    fn a_base32_seed_reads_as_its_bytes_whatever_its_case_and_spacing() {
        // "12345678901234567890" in base32.
        let written = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";
        assert_eq!(seed(written).as_deref(), Some(RFC_SEED));
        assert_eq!(seed("gezd gnbv gy3t qojq gezd gnbv gy3t qojq").as_deref(), Some(RFC_SEED));
        assert_eq!(seed("not base32: 0189"), None);
        assert_eq!(seed(""), None);
    }
}
