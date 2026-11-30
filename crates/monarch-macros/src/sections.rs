//! Expansion of `section!` into one test per leaf (TOR §4.3).

use std::collections::HashSet;

use proc_macro2::TokenStream;
use quote::{ToTokens, quote};
use syn::spanned::Spanned;
use syn::visit::Visit;
use syn::{Block, Expr, LitStr, Macro, Stmt, Token};

use crate::args::Errors;

pub enum Node {
    Stmt(Box<Stmt>),
    Section { name: LitStr, children: Vec<Node> },
}

pub fn is_section_path(path: &syn::Path) -> bool {
    let segs: Vec<String> = path.segments.iter().map(|s| s.ident.to_string()).collect();
    matches!(
        segs.iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .as_slice(),
        ["section"] | ["monarch_test", "section"]
    )
}

/// The `section!` invocation a statement is, and the attributes on it.
fn section_macro(stmt: &Stmt) -> Option<(&Macro, &[syn::Attribute])> {
    let (mac, attrs) = match stmt {
        Stmt::Macro(m) => (&m.mac, &m.attrs[..]),
        Stmt::Expr(Expr::Macro(m), _) => (&m.mac, &m.attrs[..]),
        _ => return None,
    };
    is_section_path(&mac.path).then_some((mac, attrs))
}

pub const PLACEMENT_MSG: &str = "`section!` must be a statement directly in the test function body \
     or directly in another section's body (TOR-MON-032)";

struct NestedSectionFinder<'a> {
    errs: &'a mut Errors,
}

impl<'ast> Visit<'ast> for NestedSectionFinder<'_> {
    fn visit_macro(&mut self, mac: &'ast Macro) {
        if is_section_path(&mac.path) {
            self.errs.push(mac.path.span(), PLACEMENT_MSG);
        }
    }
}

/// Builds the section tree, reporting TOR-MON-032, 033, 034, and 039 errors.
pub fn build(stmts: &[Stmt], errs: &mut Errors) -> Vec<Node> {
    let mut nodes = Vec::new();
    let mut names = HashSet::new();
    for stmt in stmts {
        let Some((mac, attrs)) = section_macro(stmt) else {
            NestedSectionFinder { errs }.visit_stmt(stmt);
            nodes.push(Node::Stmt(Box::new(stmt.clone())));
            continue;
        };
        for attr in attrs {
            errs.push(
                attr.span(),
                "a `section!` statement cannot carry an attribute; a section is part of every \
                 build of its test (TOR-MON-039)",
            );
        }
        let parsed = mac.parse_body_with(|input: syn::parse::ParseStream| {
            let name: LitStr = input.parse()?;
            input.parse::<Token![,]>()?;
            let block: Block = input.parse()?;
            Ok((name, block))
        });
        let (name, block) = match parsed {
            Ok(v) => v,
            Err(e) => {
                errs.push(
                    e.span(),
                    "expected `section!(\"name\", { ... })` (TOR-MON-252)",
                );
                continue;
            }
        };
        let value = name.value();
        if value.trim().is_empty() {
            errs.push(
                name.span(),
                "section name is empty or whitespace-only (TOR-MON-034)",
            );
        } else if value.chars().any(char::is_control) {
            errs.push(
                name.span(),
                "section name contains a control character, which a test identity cannot carry \
                 in a listing or a target command (TOR-MON-034)",
            );
        } else if value.contains(':') {
            errs.push(
                name.span(),
                "section name contains `:`, which separates the parts of a test identity (TOR-MON-034)",
            );
        } else if !names.insert(value.clone()) {
            errs.push(
                name.span(),
                format!(
                    "another section in the same scope is already named \"{value}\" (TOR-MON-033)"
                ),
            );
        }
        let children = build(&block.stmts, errs);
        nodes.push(Node::Section { name, children });
    }
    nodes
}

pub fn first_section(nodes: &[Node]) -> Option<&LitStr> {
    nodes.iter().find_map(|n| match n {
        Node::Section { name, .. } => Some(name),
        Node::Stmt(_) => None,
    })
}

/// Every path from the root to a leaf section, as indices into each level.
pub fn leaf_paths(nodes: &[Node]) -> Vec<Vec<usize>> {
    fn walk(nodes: &[Node], prefix: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        for (i, node) in nodes.iter().enumerate() {
            if let Node::Section { children, .. } = node {
                prefix.push(i);
                if first_section(children).is_some() {
                    walk(children, prefix, out);
                } else {
                    out.push(prefix.clone());
                }
                prefix.pop();
            }
        }
    }
    let mut out = Vec::new();
    walk(nodes, &mut Vec::new(), &mut out);
    out
}

pub fn path_names<'a>(nodes: &'a [Node], path: &[usize]) -> Vec<&'a LitStr> {
    let mut names = Vec::new();
    let mut level = nodes;
    for &i in path {
        let Node::Section { name, children } = &level[i] else {
            unreachable!("leaf paths index sections only");
        };
        names.push(name);
        level = children;
    }
    names
}

/// The statements one leaf executes (TOR-MON-031).
pub fn render(nodes: &[Node], path: &[usize]) -> TokenStream {
    let mut out = TokenStream::new();
    for (i, node) in nodes.iter().enumerate() {
        match node {
            Node::Stmt(stmt) => stmt.to_tokens(&mut out),
            Node::Section { children, .. } if path.first() == Some(&i) => {
                let inner = render(children, &path[1..]);
                // A statement, so a body ending in an expression such as `check!(..)` compiles.
                out.extend(quote!({ #inner };));
            }
            Node::Section { .. } => {}
        }
    }
    out
}
