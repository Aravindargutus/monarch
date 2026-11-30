#![allow(dead_code)]

use monarch_test::{TestDef, registered};

pub fn find(id: &str) -> &'static TestDef {
    registered()
        .into_iter()
        .find(|t| t.id == id)
        .unwrap_or_else(|| panic!("no test registered as {id}; registered: {:?}", ids()))
}

pub fn ids() -> Vec<&'static str> {
    registered().into_iter().map(|t| t.id).collect()
}

pub fn ids_with_prefix(prefix: &str) -> Vec<&'static str> {
    ids()
        .into_iter()
        .filter(|id| id.starts_with(prefix))
        .collect()
}
