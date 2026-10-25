//! What the about page tells of the app: its version, the commit it was built from and the
//! open-source material in it, each with its license.
//!
//! The viewer library does not know which program it is part of: the app gives its own
//! [`AboutInfo`] ([`Viewer::set_about`]), which the app's build generates from the app's
//! dependency tree (`Cargo.lock`, read through `cargo metadata`) and from the `NOTICE` file of
//! its repository (`slideglance-about-build`).

use crate::Viewer;

/// The app's name. It is the product's name and is never translated.
pub const APP_NAME: &str = "SlideGlance Viewer";

/// The app's logo: the SlideGlance mark (`SlideGlance/slideglance` `apps/landing/icon.svg`, MIT,
/// © SimpleCORE Inc.; `NOTICE` names its source).
pub const LOGO_SVG: &str = include_str!("../assets/slideglance-icon.svg");

/// The app's icon: the logo drawn at 1024 px inside the 100 px margin of a macOS app icon,
/// with transparent rounded corners (the 1024 px image of `apps/desktop/packaging/AppIcon.icns`).
pub const APP_ICON_PNG: &[u8] = include_bytes!("../assets/slideglance-icon.png");

/// The address of the app's source repository.
pub const REPOSITORY: &str = "https://github.com/SlideGlance/slideglance-viewer";

/// What the app gives the about page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AboutInfo {
    /// The app's version.
    pub version: &'static str,
    /// The commit the app was built from, when the build could tell.
    pub commit: Option<&'static str>,
    /// The open-source material in the app, by name.
    pub licenses: &'static [License],
    /// The rows the page lists, in order, each standing for entries of `licenses`; the entries
    /// no row stands for are the page's last row, the other libraries.
    pub groups: &'static [LicenseGroup],
    /// The license texts the entries of `licenses` point at, each text once.
    pub texts: &'static [&'static str],
}

/// What a piece of open-source material is used for, when it is not a library of the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use {
    /// The icons the app draws.
    Icons,
    /// The font the app's own text is set in.
    UiFont,
    /// The fonts of the app font set.
    AppFonts,
    /// The app's logo.
    Logo,
}

/// Where a piece of material is used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UsedBy {
    /// Material that is not a library: what it is used for.
    Purpose(Use),
    /// A library: the crates that depend on it directly, the first of them named here, and how
    /// many more there are.
    Crates {
        names: &'static [&'static str],
        more: u32,
    },
}

/// One row of the open-source list: a name, the licenses of what it stands for, what it is used
/// for (the l10n keys of the uses' names) and the entries of [`AboutInfo::licenses`] it stands
/// for, by their place there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LicenseGroup {
    pub name: &'static str,
    pub license: &'static str,
    pub uses: &'static [&'static str],
    pub members: &'static [u32],
}

/// One entry of the open-source list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct License {
    /// The material's name.
    pub name: &'static str,
    /// Its version, empty when it has none.
    pub version: &'static str,
    /// Its license as an SPDX expression (`MIT OR Apache-2.0`).
    pub license: &'static str,
    /// Where it is used.
    pub used_by: UsedBy,
    /// The index in [`AboutInfo::texts`] of its license text; `None` when its package carries
    /// no license file.
    pub text: Option<u32>,
}

impl AboutInfo {
    /// The entries no group stands for, in the list's order.
    #[must_use]
    pub fn others(&self) -> Vec<&License> {
        self.licenses
            .iter()
            .enumerate()
            .filter(|(i, _)| !self.groups.iter().any(|g| g.members.contains(&(*i as u32))))
            .map(|(_, entry)| entry)
            .collect()
    }

    /// What opening a row shows for `entries`: each license text once, after the names and
    /// versions of the entries that carry it, and the entries without a text named with
    /// `no_text`.
    #[must_use]
    pub fn texts_of(&self, entries: &[&License], no_text: &str) -> String {
        let label = |e: &License| match e.version.is_empty() {
            true => e.name.to_owned(),
            false => format!("{} {}", e.name, e.version),
        };
        let mut blocks: Vec<(Vec<String>, &str)> = Vec::new();
        let mut bare = Vec::new();
        for entry in entries {
            match self.text_of(entry) {
                Some(text) => match blocks.iter_mut().find(|(_, t)| *t == text) {
                    Some((names, _)) => names.push(label(entry)),
                    None => blocks.push((vec![label(entry)], text)),
                },
                None => bare.push(label(entry)),
            }
        }
        let mut out: Vec<String> = blocks
            .into_iter()
            .map(|(names, text)| format!("{}\n\n{text}", names.join(", ")))
            .collect();
        if !bare.is_empty() {
            out.push(format!("{}\n\n{no_text}", bare.join(", ")));
        }
        out.join("\n\n\n")
    }

    /// The license text of `entry`, `None` when its package carries none.
    #[must_use]
    pub fn text_of(&self, entry: &License) -> Option<&'static str> {
        self.texts.get(entry.text? as usize).copied()
    }

    /// The text 「버전 정보 복사」 puts on the clipboard: the app's name, version, commit and the
    /// operating system, one to a line. These are identifiers, not screen text, so they are the
    /// same in every language.
    #[must_use]
    pub fn version_text(&self) -> String {
        let mut text = format!("{APP_NAME}\nVersion: {}\n", self.version);
        if let Some(commit) = self.commit {
            text.push_str(&format!("Commit: {commit}\n"));
        }
        text.push_str(&format!(
            "OS: {} {}\n",
            std::env::consts::OS,
            std::env::consts::ARCH
        ));
        text
    }
}

impl Viewer {
    /// Gives the about page the app's version, commit and open-source list.
    pub fn set_about(&mut self, about: AboutInfo) {
        self.about = Some(about);
    }

    /// What the app gave the about page, if it gave anything.
    #[must_use]
    pub fn about(&self) -> Option<&AboutInfo> {
        self.about.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXTS: &[&str] = &["MIT text"];
    const LICENSES: &[License] = &[
        License {
            name: "taffy",
            version: "0.9.1",
            license: "MIT",
            used_by: UsedBy::Crates {
                names: &["slideglance-layout"],
                more: 0,
            },
            text: Some(0),
        },
        License {
            name: "no-file",
            version: "1.0.0",
            license: "MIT",
            used_by: UsedBy::Purpose(Use::Icons),
            text: None,
        },
    ];

    #[test]
    fn an_entry_reads_its_own_text_and_one_without_a_file_reads_none() {
        let about = AboutInfo {
            version: "1.2.3",
            commit: Some("abc1234"),
            licenses: LICENSES,
            groups: &[],
            texts: TEXTS,
        };
        assert_eq!(about.text_of(&LICENSES[0]), Some("MIT text"));
        assert_eq!(about.text_of(&LICENSES[1]), None);
    }

    #[test]
    fn the_version_text_names_the_app_the_version_the_commit_and_the_system() {
        let about = AboutInfo {
            version: "1.2.3",
            commit: Some("abc1234"),
            licenses: &[],
            groups: &[],
            texts: &[],
        };
        let text = about.version_text();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], "SlideGlance Viewer");
        assert_eq!(lines[1], "Version: 1.2.3");
        assert_eq!(lines[2], "Commit: abc1234");
        assert!(lines[3].starts_with("OS: "));
        let without = AboutInfo {
            commit: None,
            ..about
        };
        assert_eq!(without.version_text().lines().count(), 3);
    }
}
