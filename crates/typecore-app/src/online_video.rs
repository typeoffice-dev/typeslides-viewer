//! Which online videos a page lets play in a frame (viewer.md 「미디어」). A document names the
//! video's address, so it is untrusted: the frame is made only for an address the page's policy
//! admits, and the policy is the page's, not the document's.
//!
//! An address is admitted when it is `https` on the default port, is not the page's own origin
//! (a frame of the page's origin would run the document's choice with the page's privileges), and the
//! policy allows its host: [`OnlineVideo::Any`] every other host (the app's own web page),
//! [`OnlineVideo::Origins`] the listed hosts and their subdomains, [`OnlineVideo::Off`] none.

use url::Url;

/// The providers `OnlineVideo::providers` lists.
pub const PROVIDERS: [&str; 2] = ["youtube-nocookie.com", "player.vimeo.com"];

/// What a page allows of online videos.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum OnlineVideo {
    /// No online video plays.
    #[default]
    Off,
    /// An `https` video of any origin but the page's.
    Any,
    /// An `https` video of the listed hosts (each a host name or an origin) and their
    /// subdomains.
    Origins(Vec<String>),
}

impl OnlineVideo {
    /// The built-in providers ([`PROVIDERS`]).
    #[must_use]
    pub fn providers() -> Self {
        OnlineVideo::Origins(PROVIDERS.iter().map(|p| (*p).to_owned()).collect())
    }

    /// Whether the video at `address` plays in a page whose origin is `page_origin`
    /// (`https://example.org`, as `location.origin` writes it).
    #[must_use]
    pub fn admits(&self, address: &str, page_origin: &str) -> bool {
        let allowed = match self {
            OnlineVideo::Off => return false,
            OnlineVideo::Any => None,
            OnlineVideo::Origins(hosts) => Some(hosts),
        };
        let Ok(url) = Url::parse(address) else {
            return false;
        };
        if url.scheme() != "https" || url.port().is_some() {
            return false;
        }
        if url.origin().ascii_serialization() == page_origin {
            return false;
        }
        let Some(host) = url.host_str() else {
            return false;
        };
        allowed.is_none_or(|hosts| hosts.iter().any(|allowed| covers(allowed, host)))
    }
}

/// Whether the allowed `entry` (a host name or an origin) is `host` or a parent domain of it.
fn covers(entry: &str, host: &str) -> bool {
    let name = Url::parse(entry)
        .ok()
        .and_then(|u| u.host_str().map(str::to_owned))
        .unwrap_or_else(|| entry.to_ascii_lowercase());
    let name = name.trim_matches('.');
    !name.is_empty() && (host == name || host.ends_with(&format!(".{name}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = "https://host.example";

    #[test]
    fn nothing_plays_by_default() {
        assert_eq!(OnlineVideo::default(), OnlineVideo::Off);
        assert!(!OnlineVideo::Off.admits("https://player.vimeo.com/video/1", PAGE));
    }

    #[test]
    fn the_providers_and_their_subdomains_play_and_other_hosts_do_not() {
        let policy = OnlineVideo::providers();
        assert!(policy.admits("https://player.vimeo.com/video/1", PAGE));
        assert!(policy.admits("https://www.youtube-nocookie.com/embed/x", PAGE));
        assert!(!policy.admits("https://youtube.com/embed/x", PAGE));
        assert!(!policy.admits("https://evilyoutube-nocookie.com/embed/x", PAGE));
        assert!(!policy.admits("https://youtube-nocookie.com.evil.example/x", PAGE));
    }

    #[test]
    fn an_origin_names_its_host() {
        let policy = OnlineVideo::Origins(vec!["https://videos.example".into()]);
        assert!(policy.admits("https://videos.example/a", PAGE));
        assert!(policy.admits("https://cdn.videos.example/a", PAGE));
        assert!(!policy.admits("https://other.example/a", PAGE));
    }

    #[test]
    fn the_pages_own_origin_never_plays() {
        for policy in [
            OnlineVideo::Any,
            OnlineVideo::Origins(vec!["host.example".into()]),
        ] {
            assert!(!policy.admits("https://host.example/video", PAGE));
            assert!(!policy.admits("https://HOST.example/video", PAGE));
        }
        // Another origin of the same site is not the page's origin.
        assert!(OnlineVideo::Any.admits("https://cdn.host.example/video", PAGE));
    }

    #[test]
    fn only_https_on_its_default_port_plays() {
        for address in [
            "http://player.vimeo.com/video/1",
            "https://player.vimeo.com:8443/video/1",
            "data:text/html,<script>1</script>",
            "javascript:alert(1)",
            "blob:https://player.vimeo.com/x",
            "not an address",
        ] {
            assert!(!OnlineVideo::Any.admits(address, PAGE), "{address}");
            assert!(!OnlineVideo::providers().admits(address, PAGE), "{address}");
        }
    }
}
