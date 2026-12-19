//! Session-local data sources. Prompt formatting and transport live outside this crate.
mod cache;
mod catalog;
pub mod config;
pub mod directory;
pub mod git;
pub mod kubernetes;
mod probe;
pub mod tools;

pub use cache::{Cache, Generation};
pub use catalog::DEFAULTS;
use std::{
    collections::BTreeMap,
    ffi::{OsStr, OsString},
    path::PathBuf,
};

#[derive(Debug)]
pub struct Context {
    pub cwd: PathBuf,
    /// None explicitly removes a variable inherited at backend startup.
    pub environment: BTreeMap<String, Option<OsString>>,
}

impl Context {
    pub fn var(&self, name: &str) -> Option<&OsStr> {
        self.environment.get(name)?.as_deref()
    }
}

#[derive(Debug)]
pub struct Sources {
    pub directory: bool,
    pub git: bool,
    pub kubernetes: bool,
    pub tools: Vec<&'static tools::Tool>,
}
