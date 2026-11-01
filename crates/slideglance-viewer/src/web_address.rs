//! The address a deck names for an online video or a hyperlink, checked before any host receives
//! it (viewer.md 「미디어」, 「하이퍼링크와 동작」).
//!
//! A deck names the address, so it is untrusted text that the desktop hands to the system's URL
//! opener and the web app to the `src` of a sandboxed frame or to a new tab. Only a
//! [`WebAddress`] reaches any of them, and one is made only here: the text must be an `http` or `https` URL in the plain
//! `scheme://host/...` shape, with no user information, no control, white space or hidden
//! formatting character, no backslash and no length past [`MAX_LENGTH`]. The host receives the
//! parsed address written out again (ASCII, percent-encoded, the host in lower case and
//! punycode), never the deck's text, so a form that two URL parsers read differently (a tab or a
//! line feed inside, `https:///host`, `https:host`, a percent-encoded host, `0x7f.1`) is either
//! refused or becomes the one address the browser also reads.

use url::{Host, Url};

/// The longest address, in bytes, before and after it is written out again.
pub const MAX_LENGTH: usize = 2048;

/// An `http` or `https` address that passed [`WebAddress::parse`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WebAddress(String);

/// Why an address is not played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WebAddressError {
    /// Longer than [`MAX_LENGTH`] bytes.
    TooLong,
    /// A control, white space, hidden formatting or backslash character.
    Character,
    /// Not `http://` or `https://` directly followed by the authority.
    Scheme,
    /// User information (`name@`, `name:password@`, or an empty `@`) before the host.
    UserInfo,
    /// No host, or a host spelled with a percent escape.
    Host,
    /// The URL parser refused it.
    Parse,
}

impl WebAddress {
    /// The `http` or `https` address `raw` names, parsed and written out again.
    ///
    /// # Errors
    /// The first rule `raw` breaks: see [`WebAddressError`].
    pub fn parse(raw: &str) -> Result<Self, WebAddressError> {
        Self::check(raw)?;
        Self::parse_web(raw)
    }

    /// The address of a hyperlink: an `http` or `https` address as [`WebAddress::parse`] reads
    /// it, or a `mailto:` address (an opaque `mailto:name@host?subject=...`, never
    /// `mailto://...`), written out again. Spaces around `raw` are not part of it.
    ///
    /// # Errors
    /// The first rule `raw` breaks: see [`WebAddressError`].
    pub fn parse_link(raw: &str) -> Result<Self, WebAddressError> {
        let raw = raw.trim_matches(' ');
        Self::check(raw)?;
        match raw.split_once(':') {
            Some((scheme, rest)) if scheme.eq_ignore_ascii_case("mailto") => {
                if rest.is_empty() || rest.starts_with('/') {
                    return Err(WebAddressError::Scheme);
                }
                let url = Url::parse(raw).map_err(|_| WebAddressError::Parse)?;
                if url.scheme() != "mailto" || url.has_authority() || !url.cannot_be_a_base() {
                    return Err(WebAddressError::Scheme);
                }
                let written = String::from(url);
                if written.len() > MAX_LENGTH {
                    return Err(WebAddressError::TooLong);
                }
                Ok(WebAddress(written))
            }
            _ => Self::parse_web(raw),
        }
    }

    /// The length and character rules every address meets.
    fn check(raw: &str) -> Result<(), WebAddressError> {
        if raw.len() > MAX_LENGTH {
            return Err(WebAddressError::TooLong);
        }
        if raw.chars().any(is_refused_char) {
            return Err(WebAddressError::Character);
        }
        Ok(())
    }

    fn parse_web(raw: &str) -> Result<Self, WebAddressError> {
        // The shape is read from the text itself: the URL standard accepts `https:/host`,
        // `https:host` and `https:///host` and strips what a stricter parser keeps.
        let (scheme, rest) = raw.split_once("://").ok_or(WebAddressError::Scheme)?;
        if !(scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")) {
            return Err(WebAddressError::Scheme);
        }
        let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
        if authority.is_empty() {
            return Err(WebAddressError::Host);
        }
        if authority.contains('@') {
            return Err(WebAddressError::UserInfo);
        }
        if authority.contains('%') {
            return Err(WebAddressError::Host);
        }
        let url = Url::parse(raw).map_err(|_| WebAddressError::Parse)?;
        if !matches!(url.scheme(), "http" | "https") {
            return Err(WebAddressError::Scheme);
        }
        if !url.username().is_empty() || url.password().is_some() {
            return Err(WebAddressError::UserInfo);
        }
        match url.host() {
            Some(Host::Domain(name)) if !name.is_empty() => {}
            Some(Host::Ipv4(_) | Host::Ipv6(_)) => {}
            _ => return Err(WebAddressError::Host),
        }
        let written = String::from(url);
        if written.len() > MAX_LENGTH {
            return Err(WebAddressError::TooLong);
        }
        Ok(WebAddress(written))
    }

    /// The address as the host is handed it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A character no address of a deck may hold: the URL standard drops some of them silently
/// (tab, line feed, carriage return) and a browser's address bar or a shell shows others as
/// something they are not (the right-to-left override, a zero-width space).
fn is_refused_char(c: char) -> bool {
    c.is_control()
        || c.is_whitespace()
        || c == '\\'
        || matches!(
            c,
            '\u{200B}'..='\u{200F}'
                | '\u{202A}'..='\u{202E}'
                | '\u{2060}'..='\u{2064}'
                | '\u{2066}'..='\u{2069}'
                | '\u{FEFF}'
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(raw: &str) -> String {
        WebAddress::parse(raw)
            .unwrap_or_else(|e| panic!("{raw:?} refused: {e:?}"))
            .as_str()
            .to_owned()
    }

    fn refused(raw: &str) -> WebAddressError {
        WebAddress::parse(raw).expect_err(raw)
    }

    #[test]
    fn a_plain_web_address_is_handed_over_written_out_again() {
        assert_eq!(
            parsed("https://www.youtube.com/embed/x"),
            "https://www.youtube.com/embed/x"
        );
        assert_eq!(
            parsed("HTTP://Example.COM/a.mp4"),
            "http://example.com/a.mp4"
        );
        assert_eq!(parsed("https://a.com"), "https://a.com/");
        assert_eq!(
            parsed("https://a.com:8443/v?t=1&u=2#s"),
            "https://a.com:8443/v?t=1&u=2#s"
        );
        assert_eq!(parsed("https://[::1]:8080/x"), "https://[::1]:8080/x");
        // The browser reads one address out of every spelling of an IPv4 host.
        assert_eq!(parsed("http://0x7f.1/x"), "http://127.0.0.1/x");
        assert_eq!(parsed("http://2130706433/x"), "http://127.0.0.1/x");
        assert_eq!(
            parsed("https://예시.kr/영상"),
            "https://xn--vv4b11d.kr/%EC%98%81%EC%83%81"
        );
    }

    #[test]
    fn quotes_and_commas_stay_inside_one_percent_encoded_address() {
        let out = parsed("https://a.com/x,\"y\"?q=\"z\"#\"f\"");
        assert_eq!(out, "https://a.com/x,%22y%22?q=%22z%22#%22f%22");
        assert!(!out.contains('"'), "{out}");
    }

    #[test]
    fn only_http_and_https_are_web_addresses() {
        for raw in [
            "file:///Applications/Calculator.app",
            "file://host/share/x",
            "javascript:alert(1)",
            "JavaScript://a.com/%0aalert(1)",
            "data:text/html,<script>1</script>",
            "ftp://a.com/x",
            "smb://host/x",
            "vbscript:x",
            "ms-msdt:/id",
            "custom-scheme://a.com/x",
            "/bin/sh",
            "C:\\Windows\\System32\\calc.exe",
            "a.com/x",
            "",
            "http",
            "http:",
        ] {
            assert!(
                matches!(
                    refused(raw),
                    WebAddressError::Scheme | WebAddressError::Character
                ),
                "{raw:?}"
            );
        }
    }

    #[test]
    fn a_scheme_the_url_standard_repairs_is_refused() {
        // Each reads as `https://a.com/x` in the URL standard and as something else, or nothing,
        // in a parser that keeps what it is given.
        for raw in [
            "https:a.com/x",
            "https:/a.com/x",
            "https:\\\\a.com/x",
            "https:////a.com/x",
            " https://a.com/x",
            "https ://a.com/x",
            "xhttps://a.com/x",
            "https://a.com:80:90/x",
        ] {
            assert!(
                matches!(
                    refused(raw),
                    WebAddressError::Scheme
                        | WebAddressError::Character
                        | WebAddressError::Host
                        | WebAddressError::Parse
                ),
                "{raw:?}"
            );
        }
        assert_eq!(refused("https:a.com/x"), WebAddressError::Scheme);
        assert_eq!(refused("https:/a.com/x"), WebAddressError::Scheme);
    }

    #[test]
    fn an_address_without_a_host_is_refused() {
        for raw in [
            "https:///nohost",
            "https:///",
            "https://",
            "http://?x",
            "http://#x",
            "https://:443/x",
        ] {
            assert!(
                matches!(refused(raw), WebAddressError::Host | WebAddressError::Parse),
                "{raw:?}"
            );
        }
        assert_eq!(refused("https:///nohost"), WebAddressError::Host);
    }

    #[test]
    fn user_information_is_refused() {
        for raw in [
            "https://user:pw@a.com",
            "https://user@a.com/x",
            "https://@a.com/x",
            "https://:@a.com/x",
            "https://a.com@evil.example/x",
            "https://a.com:80@evil.example/x",
        ] {
            assert_eq!(refused(raw), WebAddressError::UserInfo, "{raw:?}");
        }
        // An `@` in the path or query is part of them, not user information.
        assert_eq!(parsed("https://a.com/@x?u=a@b"), "https://a.com/@x?u=a@b");
    }

    #[test]
    fn a_control_white_space_hidden_or_backslash_character_is_refused() {
        for raw in [
            "https://a.com/\u{7}",
            "https://a.com/\u{0}",
            "https://a.com/\u{7f}",
            "https://a.com/\u{85}",
            "https://a.com/\n",
            "https://a.com/\r\nHost: evil",
            "https://a.com/\t",
            "https://a.\tcom/x",
            "htt\nps://a.com/x",
            "https://a.com/ x",
            "https://a.com/x ",
            "https://a.com/\u{a0}x",
            "https://a.com/\u{3000}x",
            "https://a.com/\\x",
            "https://a.com\\@evil/x",
            "https://a.com/\u{202E}x",
            "https://a.com/\u{200B}x",
            "https://a.com/\u{feff}x",
        ] {
            assert_eq!(refused(raw), WebAddressError::Character, "{raw:?}");
        }
    }

    #[test]
    fn a_host_spelled_with_a_percent_escape_is_refused() {
        // The URL standard decodes the host (`a%2eb` is `a.b`); a stricter parser keeps `%`.
        for raw in [
            "https://a%2ecom/x",
            "https://%61.com/x",
            "https://a.com%2f.evil/x",
        ] {
            assert_eq!(refused(raw), WebAddressError::Host, "{raw:?}");
        }
        assert_eq!(parsed("https://a.com/%2e%2e/x"), "https://a.com/x");
    }

    #[test]
    fn the_length_is_bounded_before_and_after_writing_out() {
        let path = "a".repeat(MAX_LENGTH - "https://a.com/".len());
        let ok = format!("https://a.com/{path}");
        assert_eq!(ok.len(), MAX_LENGTH);
        assert_eq!(parsed(&ok), ok);
        assert_eq!(refused(&format!("{ok}a")), WebAddressError::TooLong);
        // Every `"` becomes three bytes.
        let quotes = "\"".repeat(MAX_LENGTH / 2);
        assert_eq!(
            refused(&format!("https://a.com/{quotes}")),
            WebAddressError::TooLong
        );
    }

    #[test]
    fn what_is_handed_over_is_ascii_without_a_character_a_shell_reads() {
        for raw in [
            "https://a.com/x,\"y\"",
            "https://예시.kr/영상?질의=값",
            "https://a.com/<>`{}",
            "https://a.com/a'b",
        ] {
            let out = parsed(raw);
            assert!(out.is_ascii(), "{out}");
            assert!(!out.contains(['"', '<', '>', '`', '{', '}', ' ']), "{out}");
        }
    }
}
