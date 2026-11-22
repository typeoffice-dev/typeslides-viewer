//! The apps' screen text. Every text an app shows for something it provides is a Fluent
//! message keyed by a stable identifier, kept in the crate's `strings/<language>/*.ftl`,
//! embedded at build time (`slideglance-l10n-build`) and looked up here through generated key
//! constants ([`Key`]); what a lookup gives is a [`ScreenText`], which only this crate makes.
//!
//! A [`Localizer`] holds the UI language, chosen at startup from the system's languages
//! ([`choose`]) and switched at run time ([`Localizer::set_language`]): a switch changes which
//! parsed bundle is read, parses a language the first time it is used and keeps it, and calls
//! nothing else. A lookup is a hash lookup in a parsed bundle, independent of the deck.
//!
//! Lookup order: the UI language, then the languages `icu_locale`'s fallback gives above it,
//! then `en`, then the key's identifier. Numbers in messages go through `icu_decimal` in the
//! UI language ([`Localizer::number`] for numbers outside messages) and dates through
//! `icu_datetime` ([`Localizer::date_time`]). The pseudo language `en-XA` ([`Language::Pseudo`])
//! shows the `en` text wrapped in 「⟦」「⟧」 and stretched 1.4 times, for finding cut text.

// The generated code names this crate by its path, as it does in every other crate.
extern crate self as slideglance_l10n;

mod format;
mod josa;
mod units;

use std::collections::BTreeSet;
use std::fmt;
use std::sync::{Mutex, OnceLock};

#[cfg(feature = "egui")]
use egui::WidgetText;

use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentArgs, FluentError, FluentResource, FluentValue};
use icu_datetime::input::Time;
use icu_locale::fallback::LocaleFallbacker;
use icu_locale::{DataLocale, Locale};
use unic_langid::LanguageIdentifier;

pub use format::{DateTime, parse_date_time};
pub use josa::{particle_for_number, particle_for_text};
pub use slideglance_l10n_build::SUPPORTED;
pub use units::Unit;

mod l10n {
    include!(concat!(env!("OUT_DIR"), "/l10n.rs"));
}

/// This crate's own resources (units).
pub use l10n::RESOURCES;
/// This crate's own keys (units).
pub use l10n::keys;

/// The language the apps fall back to and the key check compares every language with.
pub const FALLBACK: Language = Language::English;

/// A no-break space in a resource's text: a mark of where a text laid out in lines (a ribbon's
/// large button's name) does not break, read by [`Localizer::layout_text`]. Every other text of
/// the resource shows it as a space.
pub const KEEP_TOGETHER: char = '\u{a0}';

/// A UI language: one of [`SUPPORTED`], or the pseudo language.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Language {
    /// `ko`.
    Korean,
    /// `en`.
    English,
    /// `en-XA`: the `en` text wrapped and stretched, for testing layouts. Never chosen from
    /// the system's languages.
    Pseudo,
}

impl Language {
    /// The languages a user can choose, in [`SUPPORTED`]'s order.
    pub const CHOOSABLE: [Language; 2] = [Language::Korean, Language::English];

    /// Its BCP 47 tag.
    #[must_use]
    pub fn tag(self) -> &'static str {
        match self {
            Language::Korean => "ko",
            Language::English => "en",
            Language::Pseudo => "en-XA",
        }
    }

    /// Its name in itself, so a user who cannot read the UI language finds their own.
    #[must_use]
    pub fn native_name(self) -> &'static str {
        match self {
            Language::Korean => "한국어",
            Language::English => "English",
            Language::Pseudo => "Pseudo (en-XA)",
        }
    }

    /// The language whose tag is `tag` exactly, the pseudo language included.
    #[must_use]
    pub fn from_tag(tag: &str) -> Option<Language> {
        [Language::Korean, Language::English, Language::Pseudo]
            .into_iter()
            .find(|l| l.tag().eq_ignore_ascii_case(tag))
    }

    /// Which resource folder its text comes from: the pseudo language reads `en`.
    fn resource_tag(self) -> &'static str {
        match self {
            Language::Pseudo => FALLBACK.tag(),
            l => l.tag(),
        }
    }

    fn index(self) -> usize {
        match self {
            Language::Korean => 0,
            Language::English => 1,
            Language::Pseudo => 2,
        }
    }
}

/// The UI language for the system's languages `requested`, most wanted first (desktop:
/// `sys-locale`, web: `navigator.languages`): for each in turn, the first language on its
/// `icu_locale` fallback chain that is supported (`en-GB` → `en-001` → `en`). [`FALLBACK`]
/// when none is.
#[must_use]
pub fn choose<'a>(requested: impl IntoIterator<Item = &'a str>) -> Language {
    let fallbacker = LocaleFallbacker::new();
    for tag in requested {
        let Ok(locale) = Locale::try_from_str(tag) else {
            continue;
        };
        let mut chain = fallbacker
            .for_config(Default::default())
            .fallback_for(DataLocale::from(&locale));
        while !chain.get().is_unknown() {
            let current = chain.get().to_string();
            if let Some(l) = Language::CHOOSABLE.into_iter().find(|l| l.tag() == current) {
                return l;
            }
            chain.step();
        }
    }
    FALLBACK
}

/// A stable identifier of one screen text: a message, or one attribute of it. Made by the
/// constants `slideglance-l10n-build` generates from the `en` files.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Key {
    id: &'static str,
    attribute: Option<&'static str>,
}

impl Key {
    /// The message `id`'s value.
    #[must_use]
    pub const fn message(id: &'static str) -> Key {
        Key {
            id,
            attribute: None,
        }
    }

    /// The attribute `attribute` of the message `id`.
    #[must_use]
    pub const fn attribute(id: &'static str, attribute: &'static str) -> Key {
        Key {
            id,
            attribute: Some(attribute),
        }
    }

    /// The message's identifier.
    #[must_use]
    pub fn id(self) -> &'static str {
        self.id
    }

    /// The attribute, when the key names one.
    #[must_use]
    pub fn attribute_name(self) -> Option<&'static str> {
        self.attribute
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.attribute {
            Some(a) => write!(f, "{}.{a}", self.id),
            None => f.write_str(self.id),
        }
    }
}

/// One embedded resource file.
#[derive(Debug)]
pub struct ResourceFile {
    lang: &'static str,
    name: &'static str,
    text: &'static str,
}

impl ResourceFile {
    /// The file `name` in the language folder `lang`, holding `text`.
    #[must_use]
    pub const fn new(lang: &'static str, name: &'static str, text: &'static str) -> Self {
        ResourceFile { lang, name, text }
    }
}

/// Every resource file one crate ships.
#[derive(Debug)]
pub struct Resources {
    crate_name: &'static str,
    files: &'static [ResourceFile],
}

impl Resources {
    /// The files of the crate `crate_name`.
    #[must_use]
    pub const fn new(crate_name: &'static str, files: &'static [ResourceFile]) -> Self {
        Resources { crate_name, files }
    }

    /// The crate the files belong to.
    #[must_use]
    pub fn crate_name(&self) -> &'static str {
        self.crate_name
    }
}

/// Text an app shows for something it provides, in the UI language. Only a [`Localizer`]
/// makes one, so a widget that takes it cannot be given a literal.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ScreenText(String);

impl ScreenText {
    /// The text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The text with its layout marks ([`KEEP_TOGETHER`]) shown as spaces: what a text laid out
    /// in lines from [`Localizer::layout_text`] is named and read as.
    #[must_use]
    pub fn plain(&self) -> ScreenText {
        ScreenText(self.0.replace(KEEP_TOGETHER, " "))
    }
}

impl fmt::Display for ScreenText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(feature = "egui")]
impl From<ScreenText> for WidgetText {
    fn from(text: ScreenText) -> Self {
        WidgetText::from(text.0)
    }
}

#[derive(Clone, Debug, PartialEq)]
enum ArgValue {
    Number(f64),
    Text(String),
    Message(Box<Message>),
}

/// The values a message's variables take.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Args(Vec<(&'static str, ArgValue)>);

impl Args {
    /// No values.
    #[must_use]
    pub fn new() -> Self {
        Args::default()
    }

    /// `$name` is the number `value`, formatted in the UI language.
    #[must_use]
    pub fn number(mut self, name: &'static str, value: impl Into<f64>) -> Self {
        self.0.push((name, ArgValue::Number(value.into())));
        self
    }

    /// `$name` is the text `value`, shown as given (a path, an error, a name a user wrote).
    #[must_use]
    pub fn text(mut self, name: &'static str, value: impl fmt::Display) -> Self {
        self.0.push((name, ArgValue::Text(value.to_string())));
        self
    }

    /// `$name` is the text of `message`, written in the UI language when the message holding
    /// this value is: a reason inside a sentence, such as why an export failed, follows a
    /// language switch with it.
    #[must_use]
    pub fn message(mut self, name: &'static str, message: impl Into<Message>) -> Self {
        self.0
            .push((name, ArgValue::Message(Box::new(message.into()))));
        self
    }

    fn fluent<'a>(&'a self, localizer: &Localizer) -> FluentArgs<'a> {
        let mut args = FluentArgs::with_capacity(self.0.len());
        for (name, value) in &self.0 {
            match value {
                ArgValue::Number(n) => args.set(*name, FluentValue::from(*n)),
                ArgValue::Text(t) => args.set(*name, FluentValue::from(t.as_str())),
                ArgValue::Message(m) => {
                    let (_, text) = localizer.raw(m.key, Some(&m.args));
                    args.set(*name, FluentValue::from(text));
                }
            }
        }
        args
    }
}

/// A screen text kept to be shown later, such as a status line: its key and values, written
/// in the UI language each time it is shown, so a language switch reaches it too.
#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    /// What it says.
    pub key: Key,
    /// Its variables' values.
    pub args: Args,
}

impl Message {
    /// `key` with its variables taking `args`.
    #[must_use]
    pub fn new(key: Key, args: Args) -> Self {
        Message { key, args }
    }
}

impl From<Key> for Message {
    fn from(key: Key) -> Self {
        Message {
            key,
            args: Args::new(),
        }
    }
}

/// Why the resources did not make a bundle.
#[derive(Clone, Debug, PartialEq)]
pub enum LoadError {
    /// A file does not parse.
    Syntax {
        crate_name: &'static str,
        lang: &'static str,
        file: &'static str,
    },
    /// Two files declare the same id.
    Duplicate { lang: &'static str, errors: String },
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadError::Syntax {
                crate_name,
                lang,
                file,
            } => {
                write!(f, "{crate_name}: strings/{lang}/{file} does not parse")
            }
            LoadError::Duplicate { lang, errors } => write!(f, "{lang}: {errors}"),
        }
    }
}

impl std::error::Error for LoadError {}

type Bundle = FluentBundle<FluentResource>;

/// One language's parsed bundle and formatters, made the first time it is used.
#[derive(Default)]
struct Slot {
    bundle: OnceLock<Result<Bundle, LoadError>>,
    formats: OnceLock<format::Formats>,
}

/// The UI language and the parsed text of every language used so far.
///
/// Bound: one bundle and one set of formatters for each language used ([`Language`] has
/// three), kept until the localizer is dropped; the keys a lookup did not find, at most every
/// key the apps look up.
pub struct Localizer {
    language: Language,
    resources: Vec<&'static Resources>,
    slots: [Slot; 3],
    revision: u64,
    misses: Mutex<BTreeSet<String>>,
}

impl fmt::Debug for Localizer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Localizer")
            .field("language", &self.language)
            .field("revision", &self.revision)
            .field("loaded", &self.loaded())
            .finish_non_exhaustive()
    }
}

impl Localizer {
    /// A localizer in `language` over the crates' `resources`. Nothing is parsed until a text
    /// is looked up.
    #[must_use]
    pub fn new(language: Language, resources: &[&'static Resources]) -> Self {
        Localizer {
            language,
            resources: resources.to_vec(),
            slots: Default::default(),
            revision: 0,
            misses: Mutex::new(BTreeSet::new()),
        }
    }

    /// The UI language.
    #[must_use]
    pub fn language(&self) -> Language {
        self.language
    }

    /// Switches the UI language. Calls nothing but this: the next lookup reads the other
    /// bundle, parsed then if it never was. [`Localizer::revision`] counts the switches, so a
    /// screen that measured its text knows to measure again.
    pub fn set_language(&mut self, language: Language) {
        if language != self.language {
            self.language = language;
            self.revision += 1;
        }
    }

    /// How many times the language changed.
    #[must_use]
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// How many languages are parsed.
    #[must_use]
    pub fn loaded(&self) -> usize {
        self.slots
            .iter()
            .filter(|s| s.bundle.get().is_some())
            .count()
    }

    /// The keys a lookup did not find in any language and showed as their identifier.
    #[must_use]
    pub fn misses(&self) -> Vec<String> {
        self.misses
            .lock()
            .map(|m| m.iter().cloned().collect())
            .unwrap_or_default()
    }

    /// The bundle of `language`, parsed the first time.
    ///
    /// # Errors
    ///
    /// A file that does not parse or an id two files declare.
    pub fn bundle_status(&self, language: Language) -> Result<(), LoadError> {
        self.bundle(language).map(|_| ())
    }

    fn bundle(&self, language: Language) -> Result<&Bundle, LoadError> {
        self.slots[language.index()]
            .bundle
            .get_or_init(|| load(language, &self.resources))
            .as_ref()
            .map_err(Clone::clone)
    }

    /// The languages a lookup tries, in order: the UI language, those above it on its
    /// `icu_locale` fallback chain that are supported, then [`FALLBACK`].
    fn chain(&self) -> Vec<Language> {
        let mut chain = vec![self.language];
        if self.language != Language::Pseudo {
            let parent = choose([self.language.tag()]);
            if !chain.contains(&parent) {
                chain.push(parent);
            }
        }
        if !chain.contains(&FALLBACK) {
            chain.push(FALLBACK);
        }
        chain
    }

    /// The text of `key` in the UI language.
    #[must_use]
    pub fn text(&self, key: Key) -> ScreenText {
        self.format(key, None)
    }

    /// The text of `key` in the UI language with its variables taking `args`.
    #[must_use]
    pub fn text_with(&self, key: Key, args: &Args) -> ScreenText {
        self.format(key, Some(args))
    }

    /// The text of `message` in the UI language.
    #[must_use]
    pub fn message(&self, message: &Message) -> ScreenText {
        self.text_with(message.key, &message.args)
    }

    /// The text of `key` with its layout marks ([`KEEP_TOGETHER`]) kept, for a text laid out in
    /// lines that honours them; [`Localizer::text`] shows them as spaces.
    #[must_use]
    pub fn layout_text(&self, key: Key) -> ScreenText {
        self.marked(key, None)
    }

    fn format(&self, key: Key, args: Option<&Args>) -> ScreenText {
        self.marked(key, args).plain()
    }

    fn marked(&self, key: Key, args: Option<&Args>) -> ScreenText {
        let (language, text) = self.raw(key, args);
        ScreenText(match language {
            Language::Pseudo => format!("\u{27e6}{text}\u{27e7}"),
            _ => text,
        })
    }

    /// The text of `key` and the language it was found in, before the pseudo language wraps
    /// it: what a message nested in another is written as.
    fn raw(&self, key: Key, args: Option<&Args>) -> (Language, String) {
        let fluent = args.map(|a| a.fluent(self));
        for language in self.chain() {
            let Ok(bundle) = self.bundle(language) else {
                continue;
            };
            let Some(message) = bundle.get_message(key.id) else {
                continue;
            };
            let pattern = match key.attribute {
                Some(a) => message.get_attribute(a).map(|a| a.value()),
                None => message.value(),
            };
            let Some(pattern) = pattern else {
                continue;
            };
            let mut errors: Vec<FluentError> = Vec::new();
            let text = bundle
                .format_pattern(pattern, fluent.as_ref(), &mut errors)
                .into_owned();
            if !errors.is_empty() {
                self.miss(format!("{key}: {errors:?}"));
            }
            return (language, text);
        }
        self.miss(key.to_string());
        (FALLBACK, key.to_string())
    }

    fn miss(&self, what: String) {
        if let Ok(mut misses) = self.misses.lock() {
            misses.insert(what);
        }
    }

    /// The text of `unit`'s name.
    #[must_use]
    pub fn unit(&self, unit: Unit) -> ScreenText {
        self.text(unit.key())
    }

    fn formats(&self) -> &format::Formats {
        self.slots[self.language.index()]
            .formats
            .get_or_init(|| format::Formats::new(self.language.resource_tag()))
    }

    /// The name of `language` in itself ([`Language::native_name`]), the same whatever the UI
    /// language is, so a user who cannot read the UI language still finds theirs.
    #[must_use]
    pub fn language_name(&self, language: Language) -> ScreenText {
        ScreenText(language.native_name().to_owned())
    }

    /// `value` written in the UI language, with `fraction` digits after the point when given
    /// (rounded half to even), else as many as it has.
    #[must_use]
    pub fn number(&self, value: f64, fraction: Option<u8>) -> ScreenText {
        ScreenText(self.formats().number(value, fraction))
    }

    /// `at` as the recent list writes a modified date, relative to `now`: today with the time of
    /// day, yesterday, this year without the year, earlier with it. Both are local times; no
    /// clock is read, so a caller (a test too) decides what `now` is. Needs the resources of
    /// this crate ([`RESOURCES`]) among those the localizer was made from.
    #[must_use]
    pub fn relative_date(&self, at: &DateTime, now: &DateTime) -> ScreenText {
        let (y, m, d) = civil(at);
        let days = |t: &DateTime| {
            let (y, m, d) = civil(t);
            days_from_civil(y, m, d)
        };
        let ago = days(now) - days(at);
        let (key, args) = if ago == 0 {
            let hour24 = i64::from(at.time.hour.number());
            let hour = match hour24 % 12 {
                0 => 12,
                h => h,
            };
            (
                keys::DATE_TODAY,
                Args::new()
                    .number("meridiem", i64::from(hour24 >= 12) as f64)
                    .number("hour", hour as f64)
                    .text("minute", format!("{:02}", at.time.minute.number())),
            )
        } else if ago == 1 {
            (keys::DATE_YESTERDAY, Args::new())
        } else {
            let args = Args::new()
                .number("month", m as f64)
                .number("day", d as f64);
            if y == civil(now).0 {
                (keys::DATE_THIS_YEAR, args)
            } else {
                (keys::DATE_EARLIER, args.number("year", y as f64))
            }
        };
        self.text_with(key, &args)
    }

    /// The time of day `hour`:`minute` written in the UI language, as a clock shows it
    /// (「오후 2:40」, 「2:40 PM」).
    #[must_use]
    pub fn time_of_day(&self, hour: u8, minute: u8) -> ScreenText {
        match Time::try_new(hour, minute, 0, 0) {
            Ok(at) => ScreenText(self.formats().time_of_day(&at)),
            Err(_) => ScreenText(format!("{hour}:{minute:02}")),
        }
    }

    /// `at` written in the UI language: the date and the time to the minute.
    #[must_use]
    pub fn date_time(&self, at: &DateTime) -> ScreenText {
        ScreenText(self.formats().date_time(at))
    }
}

fn load(language: Language, resources: &[&'static Resources]) -> Result<Bundle, LoadError> {
    let tag = language.resource_tag();
    let id: LanguageIdentifier = language
        .tag()
        .parse()
        .unwrap_or_else(|_| LanguageIdentifier::default());
    let mut bundle = Bundle::new_concurrent(vec![id]);
    bundle.set_use_isolating(false);
    bundle.add_builtins().map_err(|e| LoadError::Duplicate {
        lang: tag,
        errors: format!("{e:?}"),
    })?;
    bundle
        .add_function("JOSA", josa::function)
        .map_err(|e| LoadError::Duplicate {
            lang: tag,
            errors: format!("{e:?}"),
        })?;
    bundle.set_formatter(Some(format::fluent_number));
    if language == Language::Pseudo {
        bundle.set_transform(Some(format::pseudo));
    }
    for crate_resources in resources {
        for file in crate_resources.files.iter().filter(|f| f.lang == tag) {
            let resource =
                FluentResource::try_new(file.text.to_owned()).map_err(|_| LoadError::Syntax {
                    crate_name: crate_resources.crate_name,
                    lang: file.lang,
                    file: file.name,
                })?;
            bundle
                .add_resource(resource)
                .map_err(|e| LoadError::Duplicate {
                    lang: file.lang,
                    errors: format!("{e:?}"),
                })?;
        }
    }
    Ok(bundle)
}

/// The year, month (1 to 12) and day of the month of `at`.
fn civil(at: &DateTime) -> (i64, i64, i64) {
    (
        i64::from(at.date.year().extended_year()),
        i64::from(at.date.month().ordinal),
        i64::from(at.date.day_of_month().0),
    )
}

/// Days since 1970-01-01 of a proleptic Gregorian date.
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}
