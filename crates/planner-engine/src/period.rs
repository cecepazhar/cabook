//! Period keys (format document, section 5).

use crate::hijri::Hijri;
use chrono::{Datelike, Days, Months, NaiveDate, Weekday};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Day,
    Week,
    Month,
    Quarter,
    Year,
    Season,
    Book,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PeriodKey {
    Book,
    Year(i32),
    Quarter(i32, u32),
    Month(i32, u32),
    Week(i32, u32),
    Day(NaiveDate),
    Season(i32, u32),
    HijriDay(i32, u32, u32),
}

impl fmt::Display for PeriodKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::Book => f.write_str("B"),
            Self::Year(y) => write!(f, "Y:{y:04}"),
            Self::Quarter(y, q) => write!(f, "Q:{y:04}-{q}"),
            Self::Month(y, m) => write!(f, "M:{y:04}-{m:02}"),
            Self::Week(y, w) => write!(f, "W:{y:04}-{w:02}"),
            Self::Day(d) => write!(f, "D:{}", d.format("%Y-%m-%d")),
            Self::Season(y, m) => write!(f, "H:{y:04}-{m:02}"),
            Self::HijriDay(y, m, d) => write!(f, "H:{y:04}-{m:02}-{d:02}"),
        }
    }
}

fn number(s: &str, len: usize) -> Option<u32> {
    (s.len() == len && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse().ok())?
}

impl PeriodKey {
    /// Strict parse of the canonical form.
    pub fn parse(s: &str) -> Option<Self> {
        if s == "B" {
            return Some(Self::Book);
        }
        let (tag, rest) = s.split_once(':')?;
        let parts: Vec<&str> = rest.split('-').collect();
        let year = i32::try_from(number(parts.first()?, 4)?).ok()?;
        let key = match (tag, parts.as_slice()) {
            ("Y", [_]) => Self::Year(year),
            ("Q", [_, q]) => Self::Quarter(year, number(q, 1).filter(|q| (1..=4).contains(q))?),
            ("M", [_, m]) => Self::Month(year, number(m, 2).filter(|m| (1..=12).contains(m))?),
            ("W", [_, w]) => {
                let w = number(w, 2)?;
                NaiveDate::from_isoywd_opt(year, w, Weekday::Mon)?;
                Self::Week(year, w)
            }
            ("D", [_, m, d]) => {
                Self::Day(NaiveDate::from_ymd_opt(year, number(m, 2)?, number(d, 2)?)?)
            }
            ("H", [_, m]) => Self::Season(year, number(m, 2).filter(|m| (1..=12).contains(m))?),
            ("H", [_, m, d]) => Self::HijriDay(
                year,
                number(m, 2).filter(|m| (1..=12).contains(m))?,
                number(d, 2).filter(|d| (1..=30).contains(d))?,
            ),
            _ => return None,
        };
        Some(key)
    }

    pub fn kind(&self) -> Kind {
        match self {
            Self::Book => Kind::Book,
            Self::Year(_) => Kind::Year,
            Self::Quarter(..) => Kind::Quarter,
            Self::Month(..) => Kind::Month,
            Self::Week(..) => Kind::Week,
            Self::Day(_) | Self::HijriDay(..) => Kind::Day,
            Self::Season(..) => Kind::Season,
        }
    }

    pub fn of_date(date: NaiveDate, kind: Kind) -> Option<Self> {
        Some(match kind {
            Kind::Day => Self::Day(date),
            Kind::Week => Self::Week(date.iso_week().year(), date.iso_week().week()),
            Kind::Month => Self::Month(date.year(), date.month()),
            Kind::Quarter => Self::Quarter(date.year(), date.month0() / 3 + 1),
            Kind::Year => Self::Year(date.year()),
            Kind::Book => Self::Book,
            Kind::Season => return None,
        })
    }

    /// First and last Gregorian day. `None` for the book and for days that do not exist.
    pub fn span(&self, hijri: &Hijri) -> Option<(NaiveDate, NaiveDate)> {
        let months = |y, m, n| {
            let start = NaiveDate::from_ymd_opt(y, m, 1)?;
            Some((start, start.checked_add_months(Months::new(n))?.pred_opt()?))
        };
        match *self {
            Self::Book => None,
            Self::Year(y) => months(y, 1, 12),
            Self::Quarter(y, q) => months(y, (q - 1) * 3 + 1, 3),
            Self::Month(y, m) => months(y, m, 1),
            Self::Week(y, w) => {
                let start = NaiveDate::from_isoywd_opt(y, w, Weekday::Mon)?;
                Some((start, start.checked_add_days(Days::new(6))?))
            }
            Self::Day(d) => Some((d, d)),
            Self::Season(y, m) => Some((
                hijri.to_gregorian(y, m, 1)?,
                hijri.to_gregorian(y, m, hijri.length(y, m)?)?,
            )),
            Self::HijriDay(y, m, d) => hijri.to_gregorian(y, m, d).map(|g| (g, g)),
        }
    }

    /// The period of the given kind that holds this one. A week belongs to the month and
    /// year of its Thursday. `None` when the target is narrower or of another calendar.
    pub fn widen(&self, to: Kind) -> Option<Self> {
        if to == Kind::Book {
            return Some(Self::Book);
        }
        if to == self.kind() {
            return Some(*self);
        }
        if to < self.kind() {
            return None;
        }
        match *self {
            Self::HijriDay(y, m, _) => (to == Kind::Season).then_some(Self::Season(y, m)),
            Self::Season(..) | Self::Book => None,
            Self::Day(d) => Self::of_date(d, to),
            Self::Week(y, w) => Self::of_date(NaiveDate::from_isoywd_opt(y, w, Weekday::Thu)?, to),
            Self::Month(y, m) => Self::of_date(NaiveDate::from_ymd_opt(y, m, 1)?, to),
            Self::Quarter(y, _) => (to == Kind::Year).then_some(Self::Year(y)),
            Self::Year(_) => None,
        }
    }

    /// Whether data keyed by `inner` falls inside this period.
    pub fn contains(&self, inner: &Self) -> bool {
        inner.widen(self.kind()) == Some(*self)
    }

    fn step(&self, hijri: &Hijri, forward: bool) -> Option<Self> {
        match *self {
            Self::Book => None,
            Self::Season(y, m) => {
                // Seasons of a book are one Hijri year apart.
                let y = if forward { y + 1 } else { y - 1 };
                hijri.month(y, m).map(|_| Self::Season(y, m))
            }
            Self::HijriDay(y, m, d) => {
                let last = hijri.length(y, m)?;
                let d = if forward { d + 1 } else { d.checked_sub(1)? };
                (1..=last).contains(&d).then_some(Self::HijriDay(y, m, d))
            }
            _ => {
                let (start, end) = self.span(hijri)?;
                let date = if forward {
                    end.succ_opt()?
                } else {
                    start.pred_opt()?
                };
                Self::of_date(date, self.kind())
            }
        }
    }

    pub fn next(&self, hijri: &Hijri) -> Option<Self> {
        self.step(hijri, true)
    }

    pub fn previous(&self, hijri: &Hijri) -> Option<Self> {
        self.step(hijri, false)
    }
}

/// Every period of one kind that a book shows. `from` and `to` are calendar years of the
/// edition: Gregorian, or Hijri when `season_month` is given.
pub fn list(
    hijri: &Hijri,
    kind: Kind,
    from: i32,
    to: i32,
    season_month: Option<u32>,
) -> Vec<PeriodKey> {
    if kind == Kind::Book {
        return vec![PeriodKey::Book];
    }
    if let Some(m) = season_month {
        let seasons = (from..=to).filter(|y| hijri.month(*y, m).is_some());
        return match kind {
            Kind::Season => seasons.map(|y| PeriodKey::Season(y, m)).collect(),
            Kind::Day => seasons
                .flat_map(|y| {
                    (1..=hijri.length(y, m).unwrap_or(0)).map(move |d| PeriodKey::HijriDay(y, m, d))
                })
                .collect(),
            _ => Vec::new(),
        };
    }
    let (Some(start), Some(end)) = (
        NaiveDate::from_ymd_opt(from, 1, 1),
        NaiveDate::from_ymd_opt(to, 12, 31),
    ) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut key = PeriodKey::of_date(start, kind);
    while let Some(k) = key {
        if k.span(hijri).is_none_or(|(first, _)| first > end) {
            break;
        }
        out.push(k);
        key = k.next(hijri);
    }
    out
}
