//! The dispositions file (TOR-MON-150 to 152).

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use serde_json::{Map, Value};

use crate::types::Disposition;

const REQUIRED: [&str; 4] = ["test", "explanation", "reviewer", "date"];
const OPTIONAL: [&str; 1] = ["problem_report"];

/// Test identity to disposition. `registered` is every registered identity.
/// The dispositions, and the file as read, which identifies it in the
/// results (TOR-MON-161).
#[allow(clippy::type_complexity)]
pub(crate) fn read(
    path: &Path,
    registered: &HashSet<&str>,
) -> Result<(BTreeMap<String, Disposition>, crate::ident::Loaded), Vec<String>> {
    let fail = |e: std::io::Error| {
        vec![format!(
            "cannot read dispositions file {}: {e} (TOR-MON-151)",
            path.display()
        )]
    };
    let loaded = crate::ident::load(path).map_err(fail)?;
    let text = loaded.text().map_err(fail)?;
    // TOR-MON-257.
    let dispositions = parse(
        text.strip_prefix('\u{feff}').unwrap_or(text),
        path,
        registered,
    )?;
    Ok((dispositions, loaded))
}

pub(crate) fn parse(
    text: &str,
    path: &Path,
    registered: &HashSet<&str>,
) -> Result<BTreeMap<String, Disposition>, Vec<String>> {
    let mut out = BTreeMap::new();
    let mut errors = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let at = format!("{}:{}", path.display(), i + 1);
        let object = match serde_json::from_str::<Value>(line) {
            Ok(Value::Object(o)) => o,
            _ => {
                errors.push(format!("{at}: line is not a JSON object (TOR-MON-151)"));
                continue;
            }
        };
        if let Some(key) = repeated_key(line) {
            errors.push(format!(
                "{at}: field `{key}` is given more than once (TOR-MON-151)"
            ));
            continue;
        }
        match disposition(&object) {
            Err(problems) => errors.extend(
                problems
                    .into_iter()
                    .map(|p| format!("{at}: {p} (TOR-MON-151)")),
            ),
            Ok((test, d)) => {
                if !registered.contains(test.as_str()) {
                    errors.push(format!(
                        "{at}: test `{test}` is not registered (TOR-MON-152)"
                    ));
                } else if let Entry::Vacant(slot) = out.entry(test.clone()) {
                    slot.insert(d);
                } else {
                    errors.push(format!(
                        "{at}: test `{test}` has more than one disposition (TOR-MON-152)"
                    ));
                }
            }
        }
    }
    if errors.is_empty() {
        Ok(out)
    } else {
        Err(errors)
    }
}

/// The first key an object gives twice. A JSON object read as a
/// value keeps the last of repeated keys, so a second `test` or `reviewer`
/// would replace the first unnoticed.
fn repeated_key(line: &str) -> Option<String> {
    use serde::de::{Deserialize, Deserializer, IgnoredAny, MapAccess, Visitor};

    struct Keys(Option<String>);
    struct Walk;

    impl<'de> Visitor<'de> for Walk {
        type Value = Keys;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("a JSON object")
        }
        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Keys, A::Error> {
            let mut seen = HashSet::new();
            let mut repeated = None;
            while let Some(key) = map.next_key::<String>()? {
                map.next_value::<IgnoredAny>()?;
                if !seen.insert(key.clone()) && repeated.is_none() {
                    repeated = Some(key);
                }
            }
            Ok(Keys(repeated))
        }
    }

    impl<'de> Deserialize<'de> for Keys {
        fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
            d.deserialize_map(Walk)
        }
    }

    serde_json::from_str::<Keys>(line).ok().and_then(|k| k.0)
}

fn disposition(o: &Map<String, Value>) -> Result<(String, Disposition), Vec<String>> {
    let mut problems = Vec::new();
    for key in o.keys() {
        if !REQUIRED.contains(&key.as_str()) && !OPTIONAL.contains(&key.as_str()) {
            problems.push(format!("unknown field `{key}`"));
        }
    }
    let mut field = |name: &str, required: bool| -> Option<String> {
        match o.get(name) {
            None if required => {
                problems.push(format!("missing field `{name}`"));
                None
            }
            None => None,
            Some(Value::String(s)) if !s.trim().is_empty() => Some(s.clone()),
            Some(Value::String(_)) => {
                problems.push(format!("field `{name}` is empty or whitespace-only"));
                None
            }
            Some(_) => {
                problems.push(format!("field `{name}` is not a string"));
                None
            }
        }
    };
    let test = field("test", true);
    let explanation = field("explanation", true);
    let reviewer = field("reviewer", true);
    let date = field("date", true);
    let problem_report = field("problem_report", false);
    if let Some(d) = &date
        && !is_calendar_date(d)
    {
        problems.push(format!(
            "field `date` value `{d}` is not a calendar date YYYY-MM-DD"
        ));
    }
    match (test, explanation, reviewer, date) {
        (Some(test), Some(explanation), Some(reviewer), Some(date)) if problems.is_empty() => Ok((
            test,
            Disposition {
                explanation,
                reviewer,
                date,
                problem_report,
            },
        )),
        _ => Err(problems),
    }
}

pub(crate) fn is_calendar_date(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    let digits = |r: std::ops::Range<usize>| -> Option<u32> {
        s.get(r.clone())
            .filter(|p| p.bytes().all(|c| c.is_ascii_digit()))
            .and_then(|p| p.parse().ok())
    };
    let (Some(y), Some(m), Some(d)) = (digits(0..4), digits(5..7), digits(8..10)) else {
        return false;
    };
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=days).contains(&d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar_dates() {
        for ok in ["2026-11-26", "2024-02-29", "2000-02-29", "1999-12-31"] {
            assert!(is_calendar_date(ok), "{ok}");
        }
        for bad in [
            "2026-02-29",
            "1900-02-29",
            "2026-13-01",
            "2026-00-10",
            "2026-04-31",
            "2026-1-01",
            "26-11-2026",
            "2026/11/26",
            "2026-11-26T00:00",
            "",
            "２０２６-11-26",
            "20a6-11-26",
            "2026-1a-26",
            "2026-11-2b",
        ] {
            assert!(!is_calendar_date(bad), "{bad}");
        }
    }
}
