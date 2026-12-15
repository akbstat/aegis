//! Percent-encoding for the parts of a URL that carry a name.
//!
//! A name that reaches the server in a path segment is not a URL-safe
//! string: a space, a slash or a percent sign inside it would change the
//! shape of the request rather than travel as data. The encoding here
//! leaves the unreserved characters alone and escapes the rest, so the
//! server reads back exactly the name that was sent.

/// Percent-encode a string for use as a single path segment.
pub fn percent_encode_segment(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_unreserved_characters_are_left_alone() {
        assert_eq!(percent_encode_segment("aegis-CRF_1.0~x"), "aegis-CRF_1.0~x");
    }

    #[test]
    fn a_space_and_a_slash_become_escapes() {
        assert_eq!(percent_encode_segment("a b"), "a%20b");
        assert_eq!(percent_encode_segment("a/b"), "a%2Fb");
    }

    #[test]
    fn a_percent_sign_is_escaped_so_it_cannot_start_an_escape() {
        assert_eq!(percent_encode_segment("100%"), "100%25");
    }

    #[test]
    fn a_non_ascii_name_is_escaped_byte_by_byte() {
        assert_eq!(percent_encode_segment("\u{4e2d}"), "%E4%B8%AD");
    }
}
