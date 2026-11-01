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
    /// A `mailto:` address that is not a plain address list with at most a `subject` and a
    /// `body`, each once and free of control characters.
    Mail,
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
    /// it, or a `mailto:` address (an opaque `mailto:name@host?subject=...&body=...`, never
    /// `mailto://...`; its header fields are `subject` and `body` only, each once), written out
    /// again. Spaces around `raw` are not part of it.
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
                check_mailto(rest)?;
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
    c.is_control() || c.is_whitespace() || c == '\\' || is_hidden_format(c)
}

/// A formatting character that draws nothing or turns the text around: zero-width characters
/// and the bidirectional controls.
fn is_hidden_format(c: char) -> bool {
    matches!(
        c,
        '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{2069}'
            | '\u{FEFF}'
    )
}

/// The longest `to` part of a `mailto:` address, in bytes.
const MAX_MAIL_TO: usize = 1024;

/// `text` with its `%XX` escapes decoded; `None` for a `%` not followed by two hex digits or
/// bytes that are not UTF-8. A `+` stays a plus.
fn percent_decoded(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'%' {
            let hex = bytes.get(at + 1..at + 3)?;
            let digits = std::str::from_utf8(hex).ok()?;
            out.push(u8::from_str_radix(digits, 16).ok()?);
            at += 3;
        } else {
            out.push(bytes[at]);
            at += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// Checks what follows `mailto:`: the `to` part is a list of addresses (no control, white space
/// or hidden character, after decoding too) and the header fields are `subject` and `body`
/// only, each once, which a mail client may act on only as text: `attach`, `cc`, `bcc`, `from`
/// and every other field are refused, a control character in a value is refused (a line break
/// in a `body` is not one), and so is a fragment.
fn check_mailto(rest: &str) -> Result<(), WebAddressError> {
    if rest.contains('#') {
        return Err(WebAddressError::Mail);
    }
    let (to, query) = match rest.split_once('?') {
        Some((to, query)) => (to, Some(query)),
        None => (rest, None),
    };
    if to.len() > MAX_MAIL_TO {
        return Err(WebAddressError::TooLong);
    }
    let to = percent_decoded(to).ok_or(WebAddressError::Mail)?;
    if to
        .chars()
        .any(|c| c.is_control() || c.is_whitespace() || c == '\\' || is_hidden_format(c))
        || (!to.is_empty() && to.split(',').any(str::is_empty))
    {
        return Err(WebAddressError::Mail);
    }
    let Some(query) = query else {
        return Ok(());
    };
    let mut seen: Vec<String> = Vec::new();
    for field in query.split('&') {
        let (key, value) = field.split_once('=').ok_or(WebAddressError::Mail)?;
        let key = percent_decoded(key)
            .ok_or(WebAddressError::Mail)?
            .to_ascii_lowercase();
        if !matches!(key.as_str(), "subject" | "body") || seen.contains(&key) {
            return Err(WebAddressError::Mail);
        }
        let value = percent_decoded(value).ok_or(WebAddressError::Mail)?;
        for c in value.chars() {
            let line_break = key == "body" && matches!(c, '\n' | '\r');
            if (c.is_control() && !line_break) || is_hidden_format(c) {
                return Err(WebAddressError::Mail);
            }
        }
        seen.push(key);
    }
    Ok(())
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

    fn mail(raw: &str) -> Result<String, WebAddressError> {
        WebAddress::parse_link(raw).map(|a| a.as_str().to_owned())
    }

    #[test]
    fn a_mail_link_carries_a_plain_address_list_and_a_subject_and_a_body_only() {
        for raw in [
            "mailto:a@example.com",
            "mailto:a@example.com,b@example.com",
            "mailto:?subject=Hi",
            "mailto:a@example.com?subject=Q3%20report&body=Line%0Aone%0D%0Atwo",
            "MAILTO:a@example.com?SUBJECT=Hi&Body=x",
            "mailto:a@example.com?subject=a+b%2Bc",
        ] {
            assert!(mail(raw).is_ok(), "{raw}: {:?}", mail(raw));
        }
        assert_eq!(
            mail("MAILTO:a@example.com?SUBJECT=Hi").as_deref(),
            Ok("mailto:a@example.com?SUBJECT=Hi")
        );
    }

    #[test]
    fn a_mail_link_with_another_header_field_is_refused() {
        for raw in [
            "mailto:a@example.com?attach=/etc/passwd",
            "mailto:a@example.com?attachment=C:%5Csecret.txt",
            "mailto:a@example.com?Attach=x",
            "mailto:a@example.com?bcc=b@example.com",
            "mailto:a@example.com?cc=b@example.com",
            "mailto:a@example.com?from=b@example.com",
            "mailto:a@example.com?to=b@example.com",
            "mailto:a@example.com?in-reply-to=x",
            "mailto:a@example.com?subject=x&bcc=y",
            "mailto:a@example.com?%61ttach=x",
            "mailto:a@example.com?x-unknown=1",
            "mailto:a@example.com?subject",
            "mailto:a@example.com?subject=x&&body=y",
            "mailto:a@example.com?",
            "mailto:a@example.com?subject=x#frag",
            "mailto:a@example.com#frag",
        ] {
            assert_eq!(mail(raw), Err(WebAddressError::Mail), "{raw}");
        }
    }

    #[test]
    fn a_mail_field_may_not_repeat() {
        for raw in [
            "mailto:a@example.com?subject=a&subject=b",
            "mailto:a@example.com?subject=a&SUBJECT=b",
            "mailto:a@example.com?body=a&body=b",
            "mailto:a@example.com?subject=a&%73ubject=b",
        ] {
            assert_eq!(mail(raw), Err(WebAddressError::Mail), "{raw}");
        }
    }

    #[test]
    fn a_mail_value_with_a_control_character_is_refused_but_a_body_may_break_lines() {
        for raw in [
            "mailto:a@example.com?subject=x%00y",
            "mailto:a@example.com?subject=x%0Ay",
            "mailto:a@example.com?subject=x%0Dy",
            "mailto:a@example.com?subject=x%09y",
            "mailto:a@example.com?subject=x%7Fy",
            "mailto:a@example.com?subject=x%C2%85y",
            "mailto:a@example.com?subject=x%1Fy",
            "mailto:a@example.com?body=x%00y",
            "mailto:a@example.com?body=x%09y",
            "mailto:a@example.com?body=x%1By",
            "mailto:a@example.com?body=x%7Fy",
            "mailto:a@example.com?subject=%E2%80%AEtxt",
            "mailto:a@example.com?subject=%FF",
            "mailto:a@example.com?subject=%C3",
            "mailto:a@example.com?subject=%zz",
            "mailto:a@example.com?subject=100%",
            "mailto:a@example.com?%0Abcc=x&subject=y",
        ] {
            assert_eq!(mail(raw), Err(WebAddressError::Mail), "{raw}");
        }
        assert!(mail("mailto:a@example.com?body=a%0Ab%0D%0Ac").is_ok());
    }

    #[test]
    fn the_to_part_of_a_mail_link_is_a_plain_address_list() {
        for raw in [
            "mailto:a@example.com%0Abcc:x@y.com",
            "mailto:a@example.com%00",
            "mailto:a@example.com%20b@example.com",
            "mailto:a@example.com,,b@example.com",
            "mailto:,a@example.com",
            "mailto:a@example.com,",
            "mailto:%E2%80%AEa@b.com",
            "mailto:a@b.com%FF",
            "mailto:a@b.com%",
        ] {
            assert!(
                matches!(mail(raw), Err(WebAddressError::Mail)),
                "{raw}: {:?}",
                mail(raw)
            );
        }
        let long = format!("mailto:{}@example.com", "a".repeat(1100));
        assert_eq!(mail(&long), Err(WebAddressError::TooLong));
        assert_eq!(mail("mailto:"), Err(WebAddressError::Scheme));
        assert_eq!(mail("mailto://a.com/x"), Err(WebAddressError::Scheme));
    }
}
