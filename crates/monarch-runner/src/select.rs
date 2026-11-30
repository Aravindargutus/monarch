//! Test selection (TOR-MON-105, 200 to 204).

use crate::cli::Options;
use crate::registry::TestDef;

/// TOR-MON-105: with `*` or `?`, a glob over the whole identity; otherwise a substring.
pub(crate) fn matches(pattern: &str, identity: &str) -> bool {
    if !pattern.contains(['*', '?']) {
        return identity.contains(pattern);
    }
    let p: Vec<char> = pattern.chars().collect();
    let s: Vec<char> = identity.chars().collect();
    let (mut pi, mut si) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    while si < s.len() {
        if pi < p.len() && (p[pi] == '?' || (p[pi] != '*' && p[pi] == s[si])) {
            pi += 1;
            si += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some((pi, si));
            pi += 1;
        } else if let Some((sp, ss)) = star {
            pi = sp + 1;
            si = ss + 1;
            star = Some((sp, ss + 1));
        } else {
            return false;
        }
    }
    p[pi..].iter().all(|&c| c == '*')
}

/// TOR-MON-204: every given option must be satisfied; exclusions always win.
pub(crate) fn selected(test: &TestDef, opts: &Options) -> bool {
    let filter = |f: &String| {
        if opts.exact {
            f == test.id // TOR-MON-241
        } else {
            matches(f, test.id)
        }
    };
    (opts.filters.is_empty() || opts.filters.iter().any(filter))
        && !opts.skips.iter().any(|s| matches(s, test.id))
        && (opts.tags.is_empty() || opts.tags.iter().any(|t| test.tags.contains(&t.as_str())))
        && !opts
            .skip_tags
            .iter()
            .any(|t| test.tags.contains(&t.as_str()))
}

#[cfg(test)]
mod tests {
    use super::matches;

    #[test]
    fn globs() {
        assert!(matches("a::*", "a::b::c"));
        assert!(matches("*::c", "a::b::c"));
        assert!(matches("a::?::c", "a::b::c"));
        assert!(!matches("a::?::c", "a::bb::c"));
        assert!(matches("*", ""));
        assert!(matches("a*b*c", "axxbyyc"));
        assert!(!matches("a*b*c", "axxbyy"));
        assert!(matches("**a", "a"));
        assert!(!matches("a::*", "x::a::b"), "anchored at the start");
        assert!(matches("über*", "über::x"), "characters, not bytes");
    }

    #[test]
    fn substring_without_wildcards() {
        assert!(matches("b::c", "a::b::c"));
        assert!(!matches("x", "a::b::c"));
        assert!(matches("", "anything"));
    }
}
