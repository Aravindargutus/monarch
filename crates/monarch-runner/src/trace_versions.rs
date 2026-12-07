//! The versions of the trace records given to `--trace-versions`
//! (TOR-MON-312 to 314). The file is read once and checked for form, and
//! its versions are copied into the header as given: Monarch neither reads
//! trace data nor computes the digest of a record.

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use serde::de::{self, Deserialize, Deserializer, MapAccess, Visitor};

use crate::ident::Loaded;
use crate::types::TraceVersions;

/// Reads the file once, so that the versions are parsed from the bytes its
/// digest is computed from (TOR-MON-313).
pub(crate) fn read(path: &Path) -> Result<(TraceVersions, Loaded), Vec<String>> {
    let fail = |e: String| {
        vec![format!(
            "trace versions file {}: {e} (TOR-MON-314)",
            path.display()
        )]
    };
    let loaded = crate::ident::load(path).map_err(|e| fail(format!("cannot be read: {e}")))?;
    let text = loaded
        .text()
        .map_err(|e| fail(format!("cannot be read: {e}")))?;
    let versions = parse(text).map_err(fail)?;
    Ok((versions, loaded))
}

/// One JSON object: `case_versions` and `procedure_versions`, each an object
/// of non-empty identifiers and SHA-256 digests in 64 lowercase hexadecimal
/// digits, and an optional string `schema`; no other field, and no field or
/// identifier given twice (TOR-MON-312, 314).
fn parse(text: &str) -> Result<TraceVersions, String> {
    serde_json::from_str::<File>(text)
        .map(|f| f.0)
        .map_err(|e| e.to_string())
}

/// The file, read only as a JSON object: a reader derived for a struct
/// would also take an array of its fields in order.
struct File(TraceVersions);

impl<'de> Deserialize<'de> for File {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        d.deserialize_map(FileWalk)
    }
}

const FIELDS: &[&str] = &["schema", "case_versions", "procedure_versions"];

struct FileWalk;

impl<'de> Visitor<'de> for FileWalk {
    type Value = File;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("one JSON object")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<File, A::Error> {
        let mut schema: Option<String> = None;
        let mut cases: Option<Versions> = None;
        let mut procedures: Option<Versions> = None;
        while let Some(key) = map.next_key::<String>()? {
            match key.as_str() {
                // `null` is not a string
                "schema" if schema.is_none() => schema = Some(map.next_value()?),
                "case_versions" if cases.is_none() => cases = Some(map.next_value()?),
                "procedure_versions" if procedures.is_none() => {
                    procedures = Some(map.next_value()?)
                }
                "schema" | "case_versions" | "procedure_versions" => {
                    return Err(de::Error::custom(format!(
                        "field `{key}` is given more than once"
                    )));
                }
                other => return Err(de::Error::unknown_field(other, FIELDS)),
            }
        }
        Ok(File(TraceVersions {
            schema,
            case_versions: cases
                .ok_or_else(|| de::Error::missing_field("case_versions"))?
                .0,
            procedure_versions: procedures
                .ok_or_else(|| de::Error::missing_field("procedure_versions"))?
                .0,
        }))
    }
}

/// Identifiers and their digests. A JSON object read into a map keeps the
/// last of repeated keys, so this reader refuses a repeated identifier.
struct Versions(BTreeMap<String, String>);

impl<'de> Deserialize<'de> for Versions {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        d.deserialize_map(Walk)
    }
}

struct Walk;

impl<'de> Visitor<'de> for Walk {
    type Value = Versions;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("an object of identifiers and SHA-256 digests")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Versions, A::Error> {
        let mut out = BTreeMap::new();
        while let Some(id) = map.next_key::<String>()? {
            let digest = map.next_value::<String>()?;
            if id.is_empty() {
                return Err(de::Error::custom("an identifier is empty"));
            }
            if !is_sha256(&digest) {
                return Err(de::Error::custom(format!(
                    "the digest of `{id}` is not 64 lowercase hexadecimal digits"
                )));
            }
            if out.insert(id.clone(), digest).is_some() {
                return Err(de::Error::custom(format!(
                    "identifier `{id}` is given more than once"
                )));
            }
        }
        Ok(Versions(out))
    }
}

fn is_sha256(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}
