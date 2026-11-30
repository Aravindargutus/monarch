//! `check!`, `verify!`, `assert_near!`, `assert_panics!`, `capture!` (TOR §6).

use proc_macro2::{Ident, Span, TokenStream};
use quote::{ToTokens, quote, quote_spanned};
use syn::parse::Parser;
use syn::punctuated::Punctuated;
use syn::{BinOp, Expr, Token};

fn krate() -> TokenStream {
    quote!(::monarch_test::__private)
}

fn location() -> TokenStream {
    quote_spanned!(Span::call_site()=> ::core::file!(), ::core::line!())
}

/// The argument text as written in the source, falling back to the token text
/// when the source is unavailable or is not this input: inside a
/// `macro_rules!` body the call site is the definition, such as `check!($e)`.
/// `text` without whitespace and comments, which tokens do not carry, so
/// that written source can be compared with tokens. Literals are kept whole:
/// `//` in a string is not a comment.
fn significant(text: &str) -> String {
    scan(text).0
}

/// As [`significant`], and whether `text` ends outside every comment and
/// literal, so that a comma at its end separates arguments.
fn scan(text: &str) -> (String, bool) {
    let c: Vec<char> = text.chars().collect();
    let at = |k: usize| c.get(k).copied();
    let ident = |k: usize| at(k).is_some_and(|c| c.is_alphanumeric() || c == '_');
    let mut out = String::new();
    let mut k = 0;
    while let Some(ch) = at(k) {
        let start = k;
        // `b`, `c`, `r`, `br`, and `cr` begin a literal only at the start of
        // a token, not inside an identifier such as `bar`.
        let token_start = k == 0 || !ident(k - 1);
        let mut n = k;
        if token_start && (ch == 'b' || ch == 'c') {
            n += 1;
        }
        let raw = token_start && at(n) == Some('r') && matches!(at(n + 1), Some('"' | '#'));
        if raw {
            n += 1;
        }
        let mut hashes = 0;
        while raw && at(n + hashes) == Some('#') {
            hashes += 1;
        }
        match (at(n + hashes), raw) {
            // A raw string: no escapes, ends at `"` and the same number of `#`.
            (Some('"'), true) => {
                let mut m = n + hashes + 1;
                let mut closed = false;
                while let Some(c) = at(m) {
                    m += 1;
                    if c == '"' && (0..hashes).all(|h| at(m + h) == Some('#')) {
                        m += hashes;
                        closed = true;
                        break;
                    }
                }
                if !closed {
                    return (out, false);
                }
                k = m;
            }
            // A string, byte string, or C string.
            (Some('"'), false) if n == k || (n == k + 1 && ch != 'r') => {
                let mut m = n + 1;
                let mut closed = false;
                while let Some(c) = at(m) {
                    m += if c == '\\' { 2 } else { 1 };
                    if c == '"' {
                        closed = true;
                        break;
                    }
                }
                if !closed {
                    return (out, false);
                }
                k = m;
            }
            // A character or byte literal, not a lifetime or a label.
            (Some('\''), false) if n == k || (n == k + 1 && ch == 'b') => {
                if at(n + 1) == Some('\\') {
                    let mut m = n + 3;
                    while at(m).is_some_and(|c| c != '\'') {
                        m += 1;
                    }
                    // an escape without its closing quote is not closed
                    if at(m).is_none() {
                        return (out, false);
                    }
                    k = m + 1;
                } else if at(n + 2) == Some('\'') {
                    k = n + 3;
                } else {
                    k += 1;
                }
            }
            _ if ch == '/' && at(k + 1) == Some('/') => {
                while at(k).is_some_and(|c| c != '\n') {
                    k += 1;
                }
                if at(k).is_none() {
                    return (out, false);
                }
                continue;
            }
            _ if ch == '/' && at(k + 1) == Some('*') => {
                // Block comments nest.
                let mut depth = 0;
                while let Some(c) = at(k) {
                    if c == '/' && at(k + 1) == Some('*') {
                        depth += 1;
                        k += 2;
                    } else if c == '*' && at(k + 1) == Some('/') {
                        depth -= 1;
                        k += 2;
                        if depth == 0 {
                            break;
                        }
                    } else {
                        k += 1;
                    }
                }
                if depth > 0 {
                    return (out, false);
                }
                continue;
            }
            _ if ch.is_whitespace() => {
                k += 1;
                continue;
            }
            _ => k += 1,
        }
        out.extend(&c[start..k.min(c.len())]);
    }
    (out, true)
}

fn source_text(input: &TokenStream) -> String {
    let tokens = input.to_string();
    if let Some(call) = Span::call_site().source_text()
        && let Some(open) = call.find(['(', '[', '{'])
        && call.len() > open + 1
        // the last byte is sliced off as the closing delimiter
        && call.ends_with([')', ']', '}'])
    {
        let written = call[open + 1..call.len() - 1].trim();
        if significant(written) == significant(&tokens) {
            return written.to_owned();
        }
    }
    tokens
}

fn local(name: &str) -> Ident {
    Ident::new(name, Span::mixed_site())
}

fn comparison_operator(op: &BinOp) -> Option<&'static str> {
    Some(match op {
        BinOp::Eq(_) => "==",
        BinOp::Ne(_) => "!=",
        BinOp::Lt(_) => "<",
        BinOp::Le(_) => "<=",
        BinOp::Gt(_) => ">",
        BinOp::Ge(_) => ">=",
        _ => return None,
    })
}

pub enum Kind {
    Check,
    Verify,
}

pub fn check(input: TokenStream, kind: Kind) -> syn::Result<TokenStream> {
    let expr: Expr = syn::parse2(input.clone())?;
    let text = source_text(&input);
    let k = krate();
    let loc = location();
    let kind_tokens = match kind {
        Kind::Check => quote!(#k::CheckKind::Check),
        Kind::Verify => quote!(#k::CheckKind::Verify),
    };
    let (l, r, ok) = (
        local("__monarch_lhs"),
        local("__monarch_rhs"),
        local("__monarch_ok"),
    );
    // A `$e:expr` passed through `macro_rules!` arrives in an invisible group.
    let mut inner = &expr;
    while let Expr::Group(g) = inner {
        inner = &g.expr;
    }
    let recorded = match inner {
        Expr::Binary(b) if comparison_operator(&b.op).is_some() => {
            let (lhs, rhs, op) = (&b.left, &b.right, &b.op);
            let op_text = comparison_operator(op).expect("matched");
            quote! {{
                let #l = &(#lhs);
                let #r = &(#rhs);
                let #ok: bool = #l #op #r;
                #k::record_check(
                    #kind_tokens, #loc, #text,
                    ::core::option::Option::Some((
                        #op_text,
                        &#l as &dyn ::core::fmt::Debug,
                        &#r as &dyn ::core::fmt::Debug,
                    )),
                    #ok,
                )
            }}
        }
        _ => quote! {{
            let #ok: bool = #expr;
            #k::record_check(#kind_tokens, #loc, #text, ::core::option::Option::None, #ok)
        }},
    };
    Ok(match kind {
        Kind::Check => recorded,
        Kind::Verify => quote! {
            if !#recorded {
                #k::verify_failed();
            }
        },
    })
}

pub fn assert_near(input: TokenStream) -> syn::Result<TokenStream> {
    let args = Punctuated::<Expr, Token![,]>::parse_terminated.parse2(input.clone())?;
    if args.len() != 3 {
        return Err(syn::Error::new(
            Span::call_site(),
            "monarch: `assert_near!` takes three arguments: a, b, tolerance (TOR-MON-254)",
        ));
    }
    let (a, b, tol) = (&args[0], &args[1], &args[2]);
    let text = source_text(&input);
    let (k, loc) = (krate(), location());
    Ok(quote!(#k::record_near(#loc, #text, #a, #b, #tol)))
}

pub fn assert_panics(input: TokenStream) -> syn::Result<TokenStream> {
    let expr: Expr = syn::parse2(input.clone())?;
    let text = source_text(&input);
    let (k, loc) = (krate(), location());
    Ok(quote! {
        #k::record_panics(
            #loc, #text,
            #k::catch_unwind(#k::AssertUnwindSafe(|| {
                // The expected argument is often `panic!(...)`, which diverges.
                #[allow(clippy::diverging_sub_expression)]
                let _ = #expr;
            })),
        )
    })
}

pub fn capture(input: TokenStream) -> syn::Result<TokenStream> {
    let expr: Expr = syn::parse2(input.clone())?;
    let text = source_text(&input);
    let k = krate();
    Ok(quote!(#k::record_capture(#text, &&(#expr) as &dyn ::core::fmt::Debug)))
}

pub fn fail(input: TokenStream) -> syn::Result<TokenStream> {
    if input.is_empty() {
        return Err(syn::Error::new(
            Span::call_site(),
            "monarch: `fail!` needs a message, for example `fail!(\"reason {}\", value)` (TOR-MON-254)",
        ));
    }
    let text = source_text(&input);
    let (k, loc) = (krate(), location());
    Ok(quote!(#k::record_fail(#loc, #text, ::core::format_args!(#input))))
}

/// `assert_rel!(a, b, tolerance)` and `assert_ulps!(a, b, max_ulps)`.
pub fn three_args(
    input: TokenStream,
    name: &str,
    recorder: &str,
    requirement: &str,
) -> syn::Result<TokenStream> {
    let args = Punctuated::<Expr, Token![,]>::parse_terminated.parse2(input.clone())?;
    if args.len() != 3 {
        return Err(syn::Error::new(
            Span::call_site(),
            format!("monarch: `{name}!` takes three arguments ({requirement})"),
        ));
    }
    let (a, b, c) = (&args[0], &args[1], &args[2]);
    let text = source_text(&input);
    let (k, loc) = (krate(), location());
    let f = Ident::new(recorder, Span::call_site());
    Ok(quote!(#k::#f(#loc, #text, #a, #b, #c)))
}

/// Splits source text `a, b` at its first top-level comma; `None` when absent.
/// The text after the comma that ends `value` in `text`, the arguments as
/// written. Commas also appear inside the value (between generic arguments)
/// and inside literals in it, so a comma ends the value only where the text
/// before it is the value's tokens. Brackets are not counted: one inside a
/// character literal such as `'('` would unbalance them.
fn after_value(text: &str, value: &Expr) -> Option<String> {
    let value = significant(&value.to_token_stream().to_string());
    text.char_indices()
        .filter(|&(_, c)| c == ',')
        .find(|&(i, _)| scan(&text[..i]) == (value.clone(), true))
        .map(|(i, _)| text[i + 1..].trim().to_owned())
}

fn two_exprs(input: &TokenStream, name: &str, requirement: &str) -> syn::Result<(Expr, Expr)> {
    let args = Punctuated::<Expr, Token![,]>::parse_terminated.parse2(input.clone())?;
    if args.len() != 2 {
        return Err(syn::Error::new(
            Span::call_site(),
            format!("monarch: `{name}!` takes two arguments ({requirement})"),
        ));
    }
    Ok((args[0].clone(), args[1].clone()))
}

/// `check_contains!(collection, item)` (TOR-MON-230).
pub fn check_contains(input: TokenStream) -> syn::Result<TokenStream> {
    let (coll, item) = two_exprs(&input, "check_contains", "TOR-MON-254")?;
    let text = source_text(&input);
    let (k, loc) = (krate(), location());
    let (c, i, x, ok) = (
        local("__monarch_c"),
        local("__monarch_i"),
        local("__monarch_x"),
        local("__monarch_ok"),
    );
    Ok(quote! {{
        let #c = &(#coll);
        let #i = &(#item);
        // Through `IntoIterator`, of the collection or of what it
        // dereferences to, called on Monarch's own wrapper (TOR-MON-230).
        #[allow(unused_imports)]
        use #k::{MembersDeref as _, MembersDirect as _};
        let #ok: bool = (&#k::Members(#c)).__monarch_members().any(|#x| #x == #i);
        #k::record_check(
            #k::CheckKind::Check, #loc, #text,
            ::core::option::Option::Some((
                "contains", &#c as &dyn ::core::fmt::Debug, &#i as &dyn ::core::fmt::Debug,
            )),
            #ok,
        )
    }})
}

/// `check_str_contains!(text, part)` (TOR-MON-231).
pub fn check_str_contains(input: TokenStream) -> syn::Result<TokenStream> {
    let (hay, part) = two_exprs(&input, "check_str_contains", "TOR-MON-254")?;
    let text = source_text(&input);
    let (k, loc) = (krate(), location());
    let (hv, pv) = (local("__monarch_hv"), local("__monarch_pv"));
    let (h, p, ok) = (
        local("__monarch_h"),
        local("__monarch_p"),
        local("__monarch_ok"),
    );
    // Bind references first: `let x = &(temporary);` keeps a temporary such as
    // `String::from(..)` alive for the whole check.
    Ok(quote! {{
        let #hv = &(#hay);
        let #pv = &(#part);
        let #h: &str = ::core::convert::AsRef::<str>::as_ref(#hv);
        let #p: &str = ::core::convert::AsRef::<str>::as_ref(#pv);
        let #ok: bool = #h.contains(#p);
        #k::record_check(
            #k::CheckKind::Check, #loc, #text,
            ::core::option::Option::Some((
                "str_contains", &#h as &dyn ::core::fmt::Debug, &#p as &dyn ::core::fmt::Debug,
            )),
            #ok,
        )
    }})
}

/// `check_matches!(value, pattern)`, the pattern optionally with `if guard` (TOR-MON-232).
pub fn check_matches(input: TokenStream) -> syn::Result<TokenStream> {
    let parser = |s: syn::parse::ParseStream| -> syn::Result<(Expr, TokenStream)> {
        let value: Expr = s.parse()?;
        s.parse::<Token![,]>()?;
        let rest: TokenStream = s.parse()?;
        if rest.is_empty() {
            return Err(syn::Error::new(
                Span::call_site(),
                "monarch: `check_matches!` needs a pattern (TOR-MON-254)",
            ));
        }
        Ok((value, rest))
    };
    let (value, pattern) = parser.parse2(input.clone())?;
    let text = source_text(&input);
    let pattern_text = after_value(&text, &value).unwrap_or_else(|| pattern.to_string());
    let (k, loc) = (krate(), location());
    let (v, ok) = (local("__monarch_v"), local("__monarch_ok"));
    // Matching the place `*v` gives bindings the value's own types, as
    // `match value` does, without moving the value (TOR-MON-232).
    Ok(quote! {{
        let #v = &(#value);
        let #ok: bool = ::core::matches!(*#v, #pattern);
        #k::record_check(
            #k::CheckKind::Check, #loc, #text,
            ::core::option::Option::Some((
                "matches", &#v as &dyn ::core::fmt::Debug, &#k::Raw(#pattern_text) as &dyn ::core::fmt::Debug,
            )),
            #ok,
        )
    }})
}

#[cfg(test)]
mod tests {
    use super::{scan, significant};

    #[test]
    fn comments_and_whitespace_are_not_significant() {
        assert_eq!(significant("Some(n) /* guard */ if n > 0"), "Some(n)ifn>0");
        assert_eq!(significant("a // rest\n, b"), "a,b");
        assert_eq!(significant("/* /* nested */ still */ x"), "x");
    }

    #[test]
    fn text_that_ends_inside_a_comment_or_literal() {
        assert!(!scan("x /* a").1);
        assert!(!scan("x // a").1);
        assert!(!scan("\"a").1);
        assert!(scan("x /* a */").1);
        assert!(scan("x // a\n").1);
        // an escaped character literal without its closing quote
        assert!(!scan("x, '\\x").1);
        assert!(scan("x, '\\x41'").1);
    }

    #[test]
    fn prefixed_literals_are_kept_whole() {
        assert_eq!(
            significant(r##"br#"a" // , b"#, _    /* keep */    if true"##),
            r##"br#"a" // , b"#,_iftrue"##
        );
        assert!(!scan(r##"br#"a" // "##).1, "inside a raw byte string");
        assert_eq!(
            significant(r#"b"x , y" , c"z" , b'/' , cr"/*""#),
            r#"b"x , y",c"z",b'/',cr"/*""#
        );
        assert_eq!(significant("bar \"s\" , cr"), "bar\"s\",cr");
    }

    #[test]
    fn literals_are_kept_whole() {
        assert_eq!(significant(r#""a // b" , c"#), r#""a // b",c"#);
        assert_eq!(significant(r##"r#"x /* y"# , z"##), r##"r#"x /* y"#,z"##);
        assert_eq!(significant("'/' , '\\'' , '\\n'"), r"'/','\'','\n'");
        assert_eq!(significant("&'a str /* c */"), "&'astr");
    }
}
