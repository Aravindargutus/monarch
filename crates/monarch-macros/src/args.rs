//! Parsing and validation of `name = value` parameters (TOR §4.1, §4.2).

use std::collections::HashSet;
use std::fmt::Display;

use proc_macro2::Span;
use syn::parse::{Parse, ParseStream};
use syn::punctuated::Punctuated;
use syn::spanned::Spanned;
use syn::{Expr, Ident, Lit, LitStr, Token};

#[derive(Default)]
pub struct Errors(Option<syn::Error>);

impl Errors {
    pub fn push(&mut self, span: Span, msg: impl Display) {
        let e = syn::Error::new(span, format!("monarch: {msg}"));
        match &mut self.0 {
            Some(all) => all.combine(e),
            None => self.0 = Some(e),
        }
    }

    pub fn finish(self) -> syn::Result<()> {
        self.0.map_or(Ok(()), Err)
    }
}

pub struct Param {
    pub name: Ident,
    pub value: Expr,
}

impl Parse for Param {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let name = input.parse()?;
        input.parse::<Token![=]>()?;
        let value = input.parse()?;
        Ok(Param { name, value })
    }
}

pub fn parse_params(input: ParseStream) -> syn::Result<Vec<Param>> {
    Ok(Punctuated::<Param, Token![,]>::parse_terminated(input)?
        .into_iter()
        .collect())
}

/// Where a set of parameters came from, which decides the requirement cited.
#[derive(Clone, Copy)]
pub enum Origin {
    Attribute,
    CaseOverride,
}

impl Origin {
    fn cite(self, id: &str) -> String {
        match self {
            Origin::Attribute => format!("({id})"),
            Origin::CaseOverride => format!("({id}, applied by TOR-MON-026)"),
        }
    }
}

#[derive(Default, Clone)]
pub struct Fields {
    pub req: Option<Vec<LitStr>>,
    pub test_type: Option<Ident>,
    pub method: Option<Ident>,
    pub coupling: Option<Vec<LitStr>>,
    pub test_cases: Option<Vec<LitStr>>,
    pub timeout_ms: Option<u64>,
    pub fixture: Option<syn::Path>,
    pub tags: Option<Vec<LitStr>>,
    pub expect_crash: Option<bool>,
    pub expect_stderr: Option<LitStr>,
    /// Parameter names given, valid or not.
    pub present: HashSet<String>,
}

pub fn parse_fields(params: Vec<Param>, origin: Origin, errs: &mut Errors) -> Fields {
    let mut fields = Fields::default();
    let mut seen = HashSet::new();
    for Param { name, value } in params {
        let key = name.to_string();
        let (allowed, unknown_req): (&[&str], &str) = match origin {
            Origin::Attribute => (
                &[
                    "req",
                    "test_type",
                    "method",
                    "coupling",
                    "test_cases",
                    "timeout_ms",
                    "fixture",
                    "tags",
                    "expect_crash",
                    "expect_stderr",
                ],
                "TOR-MON-010",
            ),
            Origin::CaseOverride => (
                &["req", "test_type", "method", "coupling", "test_cases"],
                "TOR-MON-028",
            ),
        };
        if !allowed.contains(&key.as_str()) {
            let msg = match (origin, key.as_str()) {
                (Origin::CaseOverride, "timeout_ms") => {
                    "`timeout_ms` cannot be overridden per case".to_string()
                }
                _ => format!(
                    "unknown parameter `{key}`; expected one of {}",
                    allowed
                        .iter()
                        .map(|a| format!("`{a}`"))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            };
            errs.push(name.span(), format!("{msg} ({unknown_req})"));
            continue;
        }
        if !seen.insert(key.clone()) {
            errs.push(
                name.span(),
                format!("parameter `{key}` is given more than once ({unknown_req})"),
            );
            continue;
        }
        fields.present.insert(key.clone());
        match key.as_str() {
            "req" => {
                fields.req = Some(identifier_list(
                    &value,
                    "req",
                    "requirement",
                    ["TOR-MON-012", "TOR-MON-014", "TOR-MON-013"],
                    origin,
                    errs,
                ))
            }
            "tags" => {
                fields.tags = Some(identifier_list(
                    &value,
                    "tags",
                    "tag",
                    ["TOR-MON-201"; 3],
                    origin,
                    errs,
                ))
            }
            "test_cases" => {
                fields.test_cases = Some(identifier_list(
                    &value,
                    "test_cases",
                    "test case",
                    ["TOR-MON-120"; 3],
                    origin,
                    errs,
                ))
            }
            "coupling" => fields.coupling = Some(coupling_list(&value, origin, errs)),
            "test_type" => {
                fields.test_type = choice(
                    &value,
                    &["Normal", "Robustness"],
                    "test_type",
                    &origin.cite("TOR-MON-015"),
                    errs,
                )
            }
            "method" => {
                fields.method = choice(
                    &value,
                    &["Hsi", "Swi", "LowLevel"],
                    "method",
                    &origin.cite("TOR-MON-016"),
                    errs,
                )
            }
            "timeout_ms" => fields.timeout_ms = timeout(&value, errs),
            "expect_crash" => match &value {
                Expr::Lit(syn::ExprLit {
                    lit: Lit::Bool(b), ..
                }) => fields.expect_crash = Some(b.value),
                other => errs.push(
                    other.span(),
                    "`expect_crash` must be `true` or `false` (TOR-MON-220)",
                ),
            },
            "expect_stderr" => match &value {
                Expr::Lit(syn::ExprLit {
                    lit: Lit::Str(s), ..
                }) if !s.value().trim().is_empty() => fields.expect_stderr = Some(s.clone()),
                other => errs.push(
                    other.span(),
                    "`expect_stderr` must be a string literal with text other than whitespace (TOR-MON-220)",
                ),
            },
            "fixture" => match &value {
                Expr::Path(p) if p.qself.is_none() => fields.fixture = Some(p.path.clone()),
                other => errs.push(
                    other.span(),
                    "`fixture` must name a type that implements `monarch_test::Fixture` (TOR-MON-180)",
                ),
            },
            _ => unreachable!("filtered by `allowed`"),
        }
    }
    fields
}

fn string_list(value: &Expr, what: &str, cite: &str, errs: &mut Errors) -> Option<Vec<LitStr>> {
    let Expr::Array(array) = value else {
        errs.push(
            value.span(),
            format!("`{what}` must be a list of string literals, for example `{what} = [\"ID-1\"]` (TOR-MON-253)"),
        );
        return None;
    };
    let mut out = Vec::new();
    for elem in &array.elems {
        match elem {
            Expr::Lit(syn::ExprLit {
                lit: Lit::Str(s), ..
            }) => out.push(s.clone()),
            other => errs.push(
                other.span(),
                format!("`{what}` elements must be string literals (TOR-MON-253)"),
            ),
        }
    }
    if array.elems.is_empty() {
        errs.push(
            array.span(),
            format!("`{what}` must contain at least one identifier {cite}"),
        );
    }
    Some(out)
}

/// A list of trace identifiers. `cites` names the requirement for an empty
/// value, for whitespace or a comma, and for a duplicate, in that order.
fn identifier_list(
    value: &Expr,
    param: &str,
    noun: &str,
    cites: [&str; 3],
    origin: Origin,
    errs: &mut Errors,
) -> Vec<LitStr> {
    let [empty, separator, duplicate] = cites.map(|c| origin.cite(c));
    let Some(list) = string_list(value, param, &empty, errs) else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    for lit in &list {
        let id = lit.value();
        if id.trim().is_empty() {
            errs.push(
                lit.span(),
                format!("{noun} identifier is empty or whitespace-only {empty}"),
            );
        } else if id.chars().any(|c| c.is_whitespace() || c == ',') {
            errs.push(
                lit.span(),
                format!("{noun} identifier `{id}` contains whitespace or a comma {separator}"),
            );
        } else if !seen.insert(id.clone()) {
            errs.push(
                lit.span(),
                format!("{noun} `{id}` is listed more than once {duplicate}"),
            );
        }
    }
    list
}

fn coupling_list(value: &Expr, origin: Origin, errs: &mut Errors) -> Vec<LitStr> {
    let cite = origin.cite("TOR-MON-017");
    let Some(list) = string_list(value, "coupling", &cite, errs) else {
        return Vec::new();
    };
    for lit in &list {
        if lit.value().trim().is_empty() {
            errs.push(
                lit.span(),
                format!("coupling identifier is empty or whitespace-only {cite}"),
            );
        }
    }
    list
}

fn choice(
    value: &Expr,
    options: &[&str],
    what: &str,
    cite: &str,
    errs: &mut Errors,
) -> Option<Ident> {
    let expected = options
        .iter()
        .map(|o| format!("`{o}`"))
        .collect::<Vec<_>>()
        .join(" or ");
    if let Expr::Path(p) = value
        && let Some(ident) = p.path.get_ident()
        && options.contains(&ident.to_string().as_str())
    {
        return Some(ident.clone());
    }
    errs.push(value.span(), format!("`{what}` must be {expected} {cite}"));
    None
}

pub const TIMEOUT_MAX_MS: u64 = 3_600_000;

fn timeout(value: &Expr, errs: &mut Errors) -> Option<u64> {
    if let Expr::Lit(syn::ExprLit {
        lit: Lit::Int(i), ..
    }) = value
        && let Ok(n) = i.base10_parse::<u64>()
        && (1..=TIMEOUT_MAX_MS).contains(&n)
    {
        return Some(n);
    }
    errs.push(
        value.span(),
        format!("`timeout_ms` must be an integer literal from 1 to {TIMEOUT_MAX_MS} (TOR-MON-018)"),
    );
    None
}

/// Complete metadata of one test, after defaults and overrides.
#[derive(Clone)]
pub struct Meta {
    pub req: Vec<LitStr>,
    pub test_type: Ident,
    pub method: Ident,
    pub coupling: Vec<LitStr>,
    pub test_cases: Vec<LitStr>,
    pub timeout_ms: Option<u64>,
    pub fixture: Option<syn::Path>,
    pub tags: Vec<LitStr>,
    pub expect_crash: bool,
    pub expect_stderr: Option<LitStr>,
}

impl Meta {
    /// Requires `req`, `test_type`, and `method` (TOR-MON-011, 015, 016).
    pub fn from_attribute(fields: Fields, errs: &mut Errors) -> Option<Meta> {
        let site = Span::call_site();
        if fields.req.is_none() {
            errs.push(site, "missing required parameter `req` (TOR-MON-011)");
        }
        if !fields.present.contains("test_type") {
            errs.push(
                site,
                "missing required parameter `test_type`; expected `Normal` or `Robustness` (TOR-MON-015)",
            );
        }
        if !fields.present.contains("method") {
            errs.push(
                site,
                "missing required parameter `method`; expected `Hsi`, `Swi`, or `LowLevel` (TOR-MON-016)",
            );
        }
        if fields.present.contains("expect_stderr") && fields.expect_crash != Some(true) {
            errs.push(
                site,
                "`expect_stderr` requires `expect_crash = true` (TOR-MON-220)",
            );
        }
        Some(Meta {
            req: fields.req?,
            test_type: fields.test_type?,
            method: fields.method?,
            coupling: fields.coupling.unwrap_or_default(),
            test_cases: fields.test_cases.unwrap_or_default(),
            timeout_ms: fields.timeout_ms,
            fixture: fields.fixture,
            tags: fields.tags.unwrap_or_default(),
            expect_crash: fields.expect_crash.unwrap_or(false),
            expect_stderr: fields.expect_stderr,
        })
    }

    pub fn with_overrides(&self, o: &Fields) -> Meta {
        Meta {
            req: o.req.clone().unwrap_or_else(|| self.req.clone()),
            test_type: o
                .test_type
                .clone()
                .unwrap_or_else(|| self.test_type.clone()),
            method: o.method.clone().unwrap_or_else(|| self.method.clone()),
            coupling: o.coupling.clone().unwrap_or_else(|| self.coupling.clone()),
            test_cases: o
                .test_cases
                .clone()
                .unwrap_or_else(|| self.test_cases.clone()),
            timeout_ms: self.timeout_ms,
            fixture: self.fixture.clone(),
            tags: self.tags.clone(),
            expect_crash: self.expect_crash,
            expect_stderr: self.expect_stderr.clone(),
        }
    }
}
