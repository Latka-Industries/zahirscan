//! Sample Rust fixture for ZahirScan code-structure e2e tests.

use std::collections::HashMap;
use std::fs::File;

/// In-memory lookup table used by the fixture.
pub struct Lookup {
    inner: HashMap<String, String>,
}

/// Outcome of a lookup.
pub enum Status {
    Hit,
    Miss,
}

/// Open a path and return the handle.
pub fn open_file(path: &str) -> File {
    File::open(path).expect("open fixture path")
}

impl Lookup {
    /// Return a stored value when present.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.inner.get(key).map(String::as_str)
    }
}
