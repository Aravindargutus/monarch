mod child;
mod cli;
mod clock;
mod dispositions;
#[doc(hidden)]
pub mod evidence;
mod exec;
pub mod fixture;
mod groups;
mod ident;
mod junit;
mod private;
mod profiles;
pub mod record;
pub mod registry;
mod reqfile;
mod run;
mod select;
mod target;
mod trace_versions;
pub mod types;

pub use fixture::Fixture;
pub use registry::{TESTS, TestDef, registered};
pub use run::{DEFAULT_TIMEOUT_MS, main};
pub use types::*;
