use std::io::ErrorKind;
use std::path::Path;

use serde::Deserialize;
use serde::Serialize;
use serde_with::DisplayFromStr;
use serde_with::serde_as;
use wdl::grammar::SupportedVersion;

use crate::spectool::Test;

/// The default path of the manifest file.
pub const MANIFEST_PATH_STR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/Manifest.toml");

/// The spec-compliance manifest file.
#[derive(Default, Debug, Deserialize, Serialize)]
pub struct Manifest {
    pub specs: Vec<SpecResults>,
}

impl Manifest {
    /// Attempt to parse a `Manifest` from the given `path`.
    ///
    /// Returns `Ok(None)` if the `path` does not exist.
    pub fn read_from_path(path: impl AsRef<Path>) -> anyhow::Result<Option<Self>> {
        let string = match std::fs::read_to_string(path) {
            Ok(s) => s,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
        };

        let mut ret: Manifest = toml::from_str(&string)?;
        ret.specs.sort_by_key(|result| result.spec_version);

        Ok(Some(ret))
    }
}

/// The results for the entire test suite of a spec version.
#[serde_as]
#[derive(Debug, Deserialize, Serialize)]
pub struct SpecResults {
    /// The version of the spec tested.
    #[serde_as(as = "DisplayFromStr")]
    pub spec_version: SupportedVersion,
    /// The commit hash to checkout on the `wdl-${spec_version}` branch.
    pub commit_hash: String,
    /// The results of the tests.
    pub results: Vec<Test>,
}
