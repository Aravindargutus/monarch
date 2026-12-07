//! Proc macros of the Monarch test harness. Behaviour is specified by TOR §4.

extern crate proc_macro;

mod args;
mod checks;
mod sections;

use proc_macro2::{Literal, Span, TokenStream};
use quote::{quote, quote_spanned};
use syn::ext::IdentExt;
use syn::parse::{ParseStream, Parser};
use syn::punctuated::Punctuated;
use syn::spanned::Spanned;
use syn::{Attribute, Expr, FnArg, Ident, Item, ItemFn, LitStr, ReturnType, Token};

use args::{Errors, Fields, Meta, Origin, Param};
use sections::Node;

/// Declares a test. See TOR-MON-010 through TOR-MON-037.
#[proc_macro_attribute]
pub fn monarch_test(
    attr: proc_macro::TokenStream,
    item: proc_macro::TokenStream,
) -> proc_macro::TokenStream {
    expand(attr.into(), item.into())
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Data-driven cases. Consumed by `#[monarch_test]`; reaching this macro
/// means it is not placed below `#[monarch_test]`.
#[proc_macro_attribute]
pub fn cases(
    _attr: proc_macro::TokenStream,
    _item: proc_macro::TokenStream,
) -> proc_macro::TokenStream {
    compile_error_tokens("`#[cases]` must be placed below `#[monarch_test]` (TOR-MON-250)")
}

/// Sections. Consumed by `#[monarch_test]`; reaching this macro means the
/// invocation is in a position `#[monarch_test]` does not expand.
#[proc_macro]
pub fn section(_input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    compile_error_tokens(
        "`section!` is only valid inside a function annotated with `#[monarch_test]`, as a \
         statement of its body or of another section's body (TOR-MON-251)",
    )
}

fn finish(result: syn::Result<TokenStream>) -> proc_macro::TokenStream {
    result.unwrap_or_else(syn::Error::into_compile_error).into()
}

/// Records a check; the test continues if it fails (TOR-MON-050 to 053).
#[proc_macro]
pub fn check(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    finish(checks::check(input.into(), checks::Kind::Check))
}

/// Records a check; the test stops if it fails (TOR-MON-054, 055).
#[proc_macro]
pub fn verify(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    finish(checks::check(input.into(), checks::Kind::Verify))
}

/// `assert_near!(a, b, tolerance)` (TOR-MON-056, 057).
#[proc_macro]
pub fn assert_near(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    finish(checks::assert_near(input.into()))
}

/// `assert_rel!(a, b, tolerance)`: relative tolerance (TOR-MON-210, 211).
#[proc_macro]
pub fn assert_rel(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    finish(checks::three_args(
        input.into(),
        "assert_rel",
        "record_rel",
        "TOR-MON-254",
    ))
}

/// `assert_ulps!(a, b, max_ulps)`: distance in units of least precision (TOR-MON-212, 213).
#[proc_macro]
pub fn assert_ulps(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    finish(checks::three_args(
        input.into(),
        "assert_ulps",
        "record_ulps",
        "TOR-MON-254",
    ))
}

/// `assert_panics!(expression)` (TOR-MON-058, 059).
#[proc_macro]
pub fn assert_panics(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    finish(checks::assert_panics(input.into()))
}

/// `fail!(format, args...)`: records a failed check with a message (TOR-MON-062, 063).
#[proc_macro]
pub fn fail(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    finish(checks::fail(input.into()))
}

/// `check_contains!(collection, item)` (TOR-MON-230).
#[proc_macro]
pub fn check_contains(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    finish(checks::check_contains(input.into()))
}

/// `check_str_contains!(text, part)` (TOR-MON-231).
#[proc_macro]
pub fn check_str_contains(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    finish(checks::check_str_contains(input.into()))
}

/// `check_matches!(value, pattern)` (TOR-MON-232).
#[proc_macro]
pub fn check_matches(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    finish(checks::check_matches(input.into()))
}

/// Types for a type-parameterised test. Consumed by `#[monarch_test]`; reaching
/// this macro means it is not placed below `#[monarch_test]`.
#[proc_macro_attribute]
pub fn types(
    _attr: proc_macro::TokenStream,
    _item: proc_macro::TokenStream,
) -> proc_macro::TokenStream {
    compile_error_tokens("`#[types]` must be placed below `#[monarch_test]` (TOR-MON-250)")
}

/// `capture!(expression)` (TOR-MON-060).
#[proc_macro]
pub fn capture(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    finish(checks::capture(input.into()))
}

fn compile_error_tokens(msg: &str) -> proc_macro::TokenStream {
    syn::Error::new(Span::call_site(), format!("monarch: {msg}"))
        .into_compile_error()
        .into()
}

struct Case {
    name: Ident,
    args: Vec<Expr>,
    args_span: Span,
    overrides: Fields,
}

fn is_attr(attr: &Attribute, name: &str) -> bool {
    let segs: Vec<String> = attr
        .path()
        .segments
        .iter()
        .map(|s| s.ident.to_string())
        .collect();
    segs.last().is_some_and(|s| s == name)
        && (segs.len() == 1 || (segs.len() == 2 && segs[0] == "monarch_test"))
}

struct RawCase {
    name: Ident,
    args: Vec<Expr>,
    args_span: Span,
    overrides: Vec<Param>,
}

fn parse_cases(attr: &Attribute, errs: &mut Errors) -> Vec<Case> {
    let parser = |input: ParseStream| -> syn::Result<Vec<RawCase>> {
        let mut out = Vec::new();
        while !input.is_empty() {
            let name: Ident = input.parse()?;
            input.parse::<Token![=]>()?;
            let content;
            let paren = syn::parenthesized!(content in input);
            let args = Punctuated::<Expr, Token![,]>::parse_terminated(&content)?;
            let mut overrides = Vec::new();
            if input.peek(Ident) && input.fork().parse::<Ident>()? == "with" {
                input.parse::<Ident>()?;
                let o;
                syn::parenthesized!(o in input);
                overrides = args::parse_params(&o)?;
            }
            out.push(RawCase {
                name,
                args: args.into_iter().collect(),
                args_span: paren.span.join(),
                overrides,
            });
            if input.is_empty() {
                break;
            }
            input.parse::<Token![,]>()?;
        }
        Ok(out)
    };
    let raw = match attr.meta.require_list() {
        Ok(list) => match parser.parse2(list.tokens.clone()) {
            Ok(raw) => raw,
            Err(e) => {
                errs.push(
                    e.span(),
                    format!(
                        "{e}; expected `#[cases(name = (value, ...) with (param = value, ...), ...)]` (TOR-MON-252)"
                    ),
                );
                return Vec::new();
            }
        },
        Err(_) => Vec::new(),
    };
    if raw.is_empty() {
        errs.push(attr.span(), "`#[cases]` contains no case (TOR-MON-023)");
    }
    let mut names = std::collections::HashSet::new();
    raw.into_iter()
        .map(
            |RawCase {
                 name,
                 args,
                 args_span,
                 overrides,
             }| {
                if !names.insert(name.unraw().to_string()) {
                    errs.push(
                        name.span(),
                        format!("another case is already named `{name}` (TOR-MON-022)"),
                    );
                }
                let overrides = args::parse_fields(overrides, Origin::CaseOverride, errs);
                Case {
                    name,
                    args,
                    args_span,
                    overrides,
                }
            },
        )
        .collect()
}

/// The span of the first `impl Trait` anywhere inside `ty`.
fn impl_trait(ty: &syn::Type) -> Option<proc_macro2::Span> {
    struct Find(Option<proc_macro2::Span>);
    impl<'ast> syn::visit::Visit<'ast> for Find {
        fn visit_type_impl_trait(&mut self, t: &'ast syn::TypeImplTrait) {
            self.0.get_or_insert(t.span());
        }
    }
    let mut find = Find(None);
    syn::visit::Visit::visit_type(&mut find, ty);
    find.0
}

fn check_signature(func: &ItemFn, generic_allowed: bool, errs: &mut Errors) {
    let sig = &func.sig;
    let msg = |what: &str| format!("`#[monarch_test]` cannot be applied to {what} (TOR-MON-019)");
    if let Some(a) = &sig.asyncness {
        errs.push(a.span(), msg("an async function"));
    }
    if let syn::Safety::Unsafe(u) = &sig.safety {
        errs.push(u.span(), msg("an unsafe function"));
    }
    let generic = !sig.generics.params.is_empty() || sig.generics.where_clause.is_some();
    if generic && !generic_allowed {
        errs.push(
            sig.generics.span(),
            msg("a generic function without `#[types]`"),
        );
    }
    // An argument of type `impl Trait` makes the function generic.
    for arg in &sig.inputs {
        if let FnArg::Typed(t) = arg
            && let Some(span) = impl_trait(&t.ty)
        {
            errs.push(
                span,
                msg("a generic function (an argument of type `impl Trait`)"),
            );
        }
    }
    if let Some(FnArg::Receiver(r)) = sig.inputs.first() {
        errs.push(r.span(), msg("a method; it applies only to free functions"));
    }
    if let ReturnType::Type(_, ty) = &sig.output
        && !matches!(&**ty, syn::Type::Tuple(t) if t.elems.is_empty())
    {
        errs.push(
            ty.span(),
            msg("a function that returns a value; the return type must be `()`"),
        );
    }
    for attr in &func.attrs {
        if is_attr(attr, "monarch_test") {
            errs.push(attr.span(), msg("a function more than once"));
        }
    }
}

fn expand(attr: TokenStream, item: TokenStream) -> syn::Result<TokenStream> {
    let params = args::parse_params.parse2(attr)?;
    let mut errs = Errors::default();
    let fields = args::parse_fields(params, Origin::Attribute, &mut errs);
    let meta = Meta::from_attribute(fields, &mut errs);

    let mut func = match syn::parse2::<Item>(item) {
        Ok(Item::Fn(f)) => f,
        Ok(other) => {
            errs.push(
                other.span(),
                "`#[monarch_test]` applies only to a free function (TOR-MON-019)",
            );
            errs.finish()?;
            unreachable!("an error was pushed");
        }
        Err(e) => return Err(e),
    };
    let has_types = func.attrs.iter().any(|a| is_attr(a, "types"));
    check_signature(&func, has_types, &mut errs);

    let (case_attrs, other_attrs): (Vec<_>, Vec<_>) =
        func.attrs.drain(..).partition(|a| is_attr(a, "cases"));
    func.attrs = other_attrs;
    for extra in case_attrs.iter().skip(1) {
        errs.push(
            extra.span(),
            "the function carries more than one `#[cases]` attribute (TOR-MON-029)",
        );
    }
    let cases = case_attrs.first().map(|a| parse_cases(a, &mut errs));

    let (type_attrs, other_attrs): (Vec<_>, Vec<_>) =
        func.attrs.drain(..).partition(|a| is_attr(a, "types"));
    func.attrs = other_attrs;
    for extra in type_attrs.iter().skip(1) {
        errs.push(
            extra.span(),
            "the function carries more than one `#[types]` attribute (TOR-MON-235)",
        );
    }
    let types = type_attrs.first().map(|a| parse_types(a, &func, &mut errs));
    if let (Some(_), Some(c)) = (&types, case_attrs.first()) {
        errs.push(
            c.span(),
            "a function with `#[types]` cannot also carry `#[cases]` (TOR-MON-235)",
        );
    }

    // TOR-MON-180: the fixture is the first parameter, declared `&mut Path`.
    let fixture = meta.as_ref().and_then(|m| m.fixture.clone());
    if let Some(path) = &fixture {
        let expected = quote!(&mut #path).to_string();
        let shown = format!("&mut {}", quote!(#path).to_string().replace(" :: ", "::"));
        match func.sig.inputs.first() {
            Some(FnArg::Typed(pt)) if {
                let ty = &pt.ty;
                quote!(#ty).to_string() == expected
            } => {}
            Some(other) => errs.push(
                other.span(),
                format!("with `fixture`, the first parameter must have type `{shown}` (TOR-MON-180)"),
            ),
            None => errs.push(
                func.sig.ident.span(),
                format!("with `fixture`, the function must take `{shown}` as its first parameter (TOR-MON-180)"),
            ),
        }
    }
    let param_count =
        func.sig.inputs.len() - usize::from(fixture.is_some() && !func.sig.inputs.is_empty());
    match &cases {
        None if param_count > 0 => errs.push(
            func.sig.inputs.span(),
            "a test function with parameters needs a `#[cases]` attribute (TOR-MON-027)",
        ),
        Some(cases) => {
            for case in cases {
                if case.args.len() != param_count {
                    errs.push(
                        case.args_span,
                        format!(
                            "case `{}` supplies {} value(s) but the function has {} parameter(s) (TOR-MON-024)",
                            case.name,
                            case.args.len(),
                            param_count
                        ),
                    );
                }
            }
        }
        None => {}
    }

    let nodes = sections::build(&func.block.stmts, &mut errs);
    let first_section = sections::first_section(&nodes);
    if let (Some(_), Some(name)) = (&cases, first_section) {
        errs.push(
            name.span(),
            "a function with `#[cases]` cannot contain `section!` (TOR-MON-036)",
        );
    }
    if let (Some(_), Some(name)) = (&types, first_section) {
        errs.push(
            name.span(),
            "a function with `#[types]` cannot contain `section!` (TOR-MON-235)",
        );
    }

    errs.finish()?;
    let meta = meta.expect("metadata is complete when no error was reported");
    Ok(generate(&func, &meta, cases, types, &nodes))
}

/// `#[types(T1, ..)]`: each type with its identity suffix (TOR-MON-233 to 235).
fn parse_types(attr: &Attribute, func: &ItemFn, errs: &mut Errors) -> Vec<(syn::Type, LitStr)> {
    let params = &func.sig.generics.params;
    let one_type_param =
        params.len() == 1 && matches!(params.first(), Some(syn::GenericParam::Type(_)));
    if !one_type_param {
        errs.push(
            func.sig.generics.span(),
            "a function with `#[types]` must have exactly one generic parameter, a type parameter (TOR-MON-235)",
        );
    }
    let parsed = attr
        .parse_args_with(Punctuated::<syn::Type, Token![,]>::parse_terminated)
        .map(|p| p.into_iter().collect::<Vec<_>>());
    let list = match parsed {
        Ok(list) => list,
        Err(e) => {
            errs.push(
                e.span(),
                format!("{e}; expected `#[types(u8, i32, ...)]` (TOR-MON-252)"),
            );
            return Vec::new();
        }
    };
    if list.is_empty() {
        errs.push(attr.span(), "`#[types]` lists no type (TOR-MON-235)");
    }
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for ty in list {
        let name: String = quote!(#ty)
            .to_string()
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        if name.contains("::") {
            errs.push(
                ty.span(),
                format!("type `{name}` contains `::`; import it and list its name (TOR-MON-235)"),
            );
        } else if !seen.insert(name.clone()) {
            errs.push(
                ty.span(),
                format!("type `{name}` is listed more than once (TOR-MON-235)"),
            );
        }
        out.push((ty.clone(), LitStr::new(&name, ty.span())));
    }
    out
}

fn generate(
    func: &ItemFn,
    meta: &Meta,
    cases: Option<Vec<Case>>,
    types: Option<Vec<(syn::Type, LitStr)>>,
    nodes: &[Node],
) -> TokenStream {
    let ident = &func.sig.ident;
    // With a fixture, each generated test sets one up and passes it first (TOR-MON-181 to 183).
    let (set_up, fixture_arg) = match &meta.fixture {
        Some(path) => (
            quote! {
                let mut __monarch_fixture =
                    ::monarch_test::__private::FixtureGuard::<#path>::set_up();
            },
            quote!(&mut *__monarch_fixture,),
        ),
        None => (TokenStream::new(), TokenStream::new()),
    };
    let fn_name = LitStr::new(&ident.unraw().to_string(), ident.span());
    let cfgs: Vec<&Attribute> = func
        .attrs
        .iter()
        .filter(|a| a.path().is_ident("cfg"))
        .collect();
    let site = Site {
        ident,
        fn_name: &fn_name,
        cfgs: &cfgs,
    };

    if let Some(types) = types {
        let regs = types.iter().map(|(ty, name)| {
            site.register(
                &[name],
                meta,
                quote!(fn __monarch_run() { #set_up #ident::<#ty>(#fixture_arg) }),
            )
        });
        return quote!(#func #(#regs)*);
    }

    if let Some(cases) = cases {
        let regs = cases.iter().map(|case| {
            let args = &case.args;
            let case_name = LitStr::new(&case.name.unraw().to_string(), case.name.span());
            site.register(
                &[&case_name],
                &meta.with_overrides(&case.overrides),
                quote!(fn __monarch_run() { #set_up #ident(#fixture_arg #(#args),*) }),
            )
        });
        return quote!(#func #(#regs)*);
    }

    let leaves = sections::leaf_paths(nodes);
    if leaves.is_empty() {
        let reg = site.register(
            &[],
            meta,
            quote!(fn __monarch_run() { #set_up #ident(#fixture_arg) }),
        );
        return quote!(#func #reg);
    }

    let attrs = &func.attrs;
    let bind_fixture = match (&meta.fixture, func.sig.inputs.first()) {
        (Some(path), Some(FnArg::Typed(pt))) => {
            let pat = &pt.pat;
            quote! {
                #[allow(unused_variables)]
                let #pat: &mut #path = &mut *__monarch_fixture;
            }
        }
        _ => TokenStream::new(),
    };
    let regs = leaves.iter().map(|path| {
        let body = sections::render(nodes, path);
        let names = sections::path_names(nodes, path);
        site.register(
            &names,
            meta,
            quote!(#(#attrs)* fn __monarch_run() { #set_up #bind_fixture #body }),
        )
    });
    quote!(#(#regs)*)
}

struct Site<'a> {
    ident: &'a Ident,
    fn_name: &'a LitStr,
    cfgs: &'a [&'a Attribute],
}

impl Site<'_> {
    /// One registry entry; `run` defines `fn __monarch_run()`.
    fn register(&self, suffix: &[&LitStr], meta: &Meta, run: TokenStream) -> TokenStream {
        let krate = quote!(::monarch_test::__private);
        let fn_name = self.fn_name;
        let span = self.ident.span();
        let file = quote_spanned!(span=> ::core::file!());
        let line = quote_spanned!(span=> ::core::line!());
        let req = &meta.req;
        let coupling = &meta.coupling;
        let test_cases = &meta.test_cases;
        let tags = &meta.tags;
        let expect_crash = meta.expect_crash;
        let expect_stderr = match &meta.expect_stderr {
            Some(s) => quote!(::core::option::Option::Some(#s)),
            None => quote!(::core::option::Option::None),
        };
        let test_type = &meta.test_type;
        let method = &meta.method;
        let timeout = match meta.timeout_ms {
            Some(ms) => {
                let ms = Literal::u64_suffixed(ms);
                quote!(::core::option::Option::Some(#ms))
            }
            None => quote!(::core::option::Option::None),
        };
        let cfgs = self.cfgs;
        // TOR-MON-038: a symbol named after the identity, so a second test
        // with the same identity in the crate fails to compile.
        let guard = quote! {
            #[used]
            #[unsafe(export_name = ::core::concat!(
                "monarch: duplicate test identity (TOR-MON-038): ",
                ::core::module_path!(), "::", #fn_name #(, "::", #suffix)*
            ))]
            static __MONARCH_IDENTITY: u8 = 0;
        };
        quote! {
            #(#cfgs)*
            const _: () = {
                #guard
                #run
                #[#krate::linkme::distributed_slice(#krate::TESTS)]
                #[linkme(crate = #krate::linkme)]
                static __MONARCH_TEST: #krate::TestDef = #krate::TestDef {
                    id: ::core::concat!(::core::module_path!(), "::", #fn_name #(, "::", #suffix)*),
                    file: #file,
                    line: #line,
                    requirements: &[#(#req),*],
                    test_type: #krate::TestType::#test_type,
                    method: #krate::TestMethod::#method,
                    coupling: &[#(#coupling),*],
                    test_cases: &[#(#test_cases),*],
                    tags: &[#(#tags),*],
                    expect_crash: #expect_crash,
                    expect_stderr: #expect_stderr,
                    timeout_ms: #timeout,
                    run: __monarch_run,
                };
            };
        }
    }
}
