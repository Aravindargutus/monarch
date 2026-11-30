//! Identifier list files: requirements (TOR-MON-080 to 084), test cases
//! (TOR-MON-121), and couplings (TOR-MON-130), all read by the same rules.

use std::collections::HashSet;
use std::path::Path;

use crate::types::InputRole;

#[derive(Clone, Copy)]
pub(crate) struct IdFile {
    /// For messages, for example "requirements file".
    pub name: &'static str,
    /// The requirement that applies TOR-MON-080 to 084 to this file, if not those themselves.
    pub via: Option<&'static str>,
    /// How the results identify the file (TOR-MON-161).
    pub role: InputRole,
}

pub(crate) const REQUIREMENTS: IdFile = IdFile {
    name: "requirements file",
    via: None,
    role: InputRole::Requirements,
};
pub(crate) const TEST_CASES: IdFile = IdFile {
    name: "test cases file",
    via: Some("TOR-MON-121"),
    role: InputRole::TestCases,
};
pub(crate) const COUPLINGS: IdFile = IdFile {
    name: "couplings file",
    via: Some("TOR-MON-130"),
    role: InputRole::Couplings,
};

impl IdFile {
    fn cite(self, id: &str) -> String {
        match self.via {
            Some(via) => format!("({id}, applied by {via})"),
            None => format!("({id})"),
        }
    }
}

/// The identifiers in the file, and the file as read, which identifies it
/// in the results (TOR-MON-161).
pub(crate) fn read(
    path: &Path,
    kind: IdFile,
) -> Result<(Vec<String>, crate::ident::Loaded), Vec<String>> {
    let fail = |e: std::io::Error| {
        vec![format!(
            "cannot read {} {}: {e} {}",
            kind.name,
            path.display(),
            kind.cite("TOR-MON-081")
        )]
    };
    let loaded = crate::ident::load(path).map_err(fail)?;
    let text = loaded.text().map_err(fail)?;
    // TOR-MON-257: a leading byte order mark is not part of the first identifier.
    let ids = parse(text.strip_prefix('\u{feff}').unwrap_or(text), path, kind)?;
    Ok((ids, loaded))
}

pub(crate) fn parse(text: &str, path: &Path, kind: IdFile) -> Result<Vec<String>, Vec<String>> {
    let mut ids = Vec::new();
    let mut seen = HashSet::new();
    let mut errors = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let id = line.trim();
        if id.is_empty() || id.starts_with('#') {
            continue;
        }
        let at = format!("{}:{}", path.display(), i + 1);
        if id.chars().any(|c| c.is_whitespace() || c == ',') {
            errors.push(format!(
                "{at}: identifier `{id}` contains whitespace or a comma {}",
                kind.cite("TOR-MON-084")
            ));
        } else if !seen.insert(id.to_owned()) {
            errors.push(format!(
                "{at}: identifier `{id}` appears more than once {}",
                kind.cite("TOR-MON-083")
            ));
        } else {
            ids.push(id.to_owned());
        }
    }
    if ids.is_empty() && errors.is_empty() {
        errors.push(format!(
            "{} {} contains no identifier {}",
            kind.name,
            path.display(),
            kind.cite("TOR-MON-082")
        ));
    }
    if errors.is_empty() {
        Ok(ids)
    } else {
        Err(errors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(text: &str) -> Result<Vec<String>, Vec<String>> {
        parse(text, Path::new("reqs.txt"), REQUIREMENTS)
    }

    #[test]
    fn trims_and_skips() {
        assert_eq!(
            p("  A \n\n# c\n\t# indented comment\r\nB\r\n").unwrap(),
            ["A", "B"]
        );
    }

    #[test]
    fn rejects() {
        assert!(p("").unwrap_err()[0].contains("TOR-MON-082"));
        assert!(p("A\nA\n").unwrap_err()[0].contains("TOR-MON-083"));
        assert!(p("A B\n").unwrap_err()[0].contains("TOR-MON-084"));
        assert!(p("A,B\n").unwrap_err()[0].contains("TOR-MON-084"));
    }

    #[test]
    fn cites_the_applying_requirement() {
        let e = parse("A A\n", Path::new("tc.txt"), TEST_CASES).unwrap_err();
        assert!(
            e[0].contains("(TOR-MON-084, applied by TOR-MON-121)"),
            "{e:?}"
        );
    }
}
