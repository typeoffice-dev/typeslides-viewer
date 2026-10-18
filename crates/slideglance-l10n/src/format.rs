//! Numbers and dates in the UI language (`icu_decimal`, `icu_datetime`), the formatter Fluent
//! calls for numbers in messages, and the pseudo language's transform.

use std::borrow::Cow;

use fixed_decimal::{Decimal, FloatPrecision};
use fluent_bundle::FluentValue;
use fluent_bundle::types::FluentNumber;
use icu_calendar::Iso;
use icu_datetime::DateTimeFormatter;
use icu_datetime::fieldsets::YMDT;
use icu_datetime::input::DateTime as IcuDateTime;
use icu_decimal::DecimalFormatter;
use icu_decimal::options::{DecimalFormatterOptions, GroupingStrategy};
use icu_locale::Locale;
use intl_memoizer::Memoizable;
use intl_memoizer::concurrent::IntlLangMemoizer;
use unic_langid::LanguageIdentifier;

/// A date and time of day, in the ISO calendar.
pub type DateTime = IcuDateTime<Iso>;

/// One language's formatters. A formatter whose data the build lacks leaves its values
/// written as Rust writes them.
pub(crate) struct Formats {
    decimal: Option<DecimalFormatter>,
    date_time: Option<DateTimeFormatter<YMDT>>,
}

impl Formats {
    pub(crate) fn new(tag: &str) -> Self {
        let locale = Locale::try_from_str(tag).unwrap_or(Locale::UNKNOWN);
        Formats {
            decimal: DecimalFormatter::try_new((&locale).into(), Default::default()).ok(),
            date_time: DateTimeFormatter::try_new((&locale).into(), YMDT::medium()).ok(),
        }
    }

    pub(crate) fn number(&self, value: f64, fraction: Option<u8>) -> String {
        let Some(decimal) = decimal_of(value, None, fraction.map(usize::from)) else {
            return value.to_string();
        };
        match &self.decimal {
            Some(f) => f.format_to_string(&decimal),
            None => decimal.to_string(),
        }
    }

    pub(crate) fn date_time(&self, at: &DateTime) -> String {
        match &self.date_time {
            Some(f) => f.format(at).to_string(),
            None => format!("{at:?}"),
        }
    }
}

/// `value` as a decimal with at least `min` and at most `max` fraction digits.
fn decimal_of(value: f64, min: Option<usize>, max: Option<usize>) -> Option<Decimal> {
    let mut d = Decimal::try_from_f64(value, FloatPrecision::RoundTrip).ok()?;
    if let Some(max) = max.and_then(|m| i16::try_from(m).ok()) {
        d.round(-max);
        d.absolute.pad_end(-max);
    }
    if let Some(min) = min.and_then(|m| i16::try_from(m).ok()) {
        d.absolute.pad_end(-min);
    }
    Some(d)
}

/// The decimal formatter Fluent memoizes per bundle language; its argument is whether to
/// group digits.
struct FluentDecimal(DecimalFormatter);

impl Memoizable for FluentDecimal {
    type Args = (bool,);
    type Error = ();

    fn construct(lang: LanguageIdentifier, args: Self::Args) -> Result<Self, Self::Error> {
        let locale = Locale::try_from_str(&lang.to_string()).map_err(|_| ())?;
        let mut options = DecimalFormatterOptions::default();
        if !args.0 {
            options.grouping_strategy = Some(GroupingStrategy::Never);
        }
        DecimalFormatter::try_new((&locale).into(), options)
            .map(FluentDecimal)
            .map_err(|_| ())
    }
}

/// Fluent's formatter: a number in a message written in the bundle's language, keeping the
/// fraction digits and grouping its options ask for.
pub(crate) fn fluent_number(value: &FluentValue, memoizer: &IntlLangMemoizer) -> Option<String> {
    let FluentValue::Number(FluentNumber { value, options }) = value else {
        return None;
    };
    let decimal = decimal_of(
        *value,
        options.minimum_fraction_digits,
        options.maximum_fraction_digits,
    )?;
    memoizer
        .with_try_get::<FluentDecimal, _, _>((options.use_grouping,), |f| {
            f.0.format_to_string(&decimal)
        })
        .ok()
}

/// How much longer the pseudo language makes a text.
pub const PSEUDO_STRETCH: f32 = 1.4;

/// The pseudo language's transform of one piece of `en` text: Latin letters swapped for
/// accented ones, so a text not looked up stands out, and the piece padded with `~` to
/// [`PSEUDO_STRETCH`] times its length in characters.
pub(crate) fn pseudo(text: &str) -> Cow<'_, str> {
    let chars = text.chars().count();
    if chars == 0 {
        return Cow::Borrowed(text);
    }
    let mut out: String = text.chars().map(accented).collect();
    let target = (chars as f32 * PSEUDO_STRETCH).ceil() as usize;
    out.extend(std::iter::repeat_n('~', target.saturating_sub(chars)));
    Cow::Owned(out)
}

fn accented(c: char) -> char {
    match c {
        'a' => 'á',
        'e' => 'é',
        'i' => 'í',
        'o' => 'ó',
        'u' => 'ú',
        'A' => 'Á',
        'E' => 'É',
        'I' => 'Í',
        'O' => 'Ó',
        'U' => 'Ú',
        'c' => 'ç',
        'n' => 'ñ',
        c => c,
    }
}
