//! A command-line tool for testing `sprocket` against all supported WDL spec
//! versions.
//!
//! **Note:** this tool is intended to be used as an internal utility for
//! testing. It is not intended to be used by a general audience.

mod manifest;
mod spectool;

use anyhow::Context;
use clap::Parser;
use wdl::grammar::SupportedVersion;

use crate::manifest::MANIFEST_PATH_STR;
use crate::manifest::Manifest;

/// A command-line utility for testing the compatibility of `sprocket` against
/// all supported WDL spec versions.
#[derive(Parser, Debug)]
#[command(author, version, about, long_about)]
pub struct Args {
    /// The version to test against.
    ///
    /// If unspecified, this will test all supported versions.
    #[arg(long)]
    version: Option<SupportedVersion>,

    /// Overwrites the manifest file with new expected results.
    #[arg(long)]
    bless: bool,
}

fn main() -> anyhow::Result<()> {
    let args = Args::parse();

    let existing_manifest =
        Manifest::read_from_path(MANIFEST_PATH_STR).context("failed to parse manifest")?;

    let versions = args.version.map_or_else(
        || SupportedVersion::all().collect(),
        |version| vec![version],
    );

    let mut results = Vec::new();
    let workspace = spectool::Workspace::new()?;

    for version in versions {
        let version_results = workspace.run(version, None)?;
        results.push(version_results);
    }

    let new_manifest = Manifest { specs: results };

    if existing_manifest.is_none() || args.bless {
        let s = toml::to_string_pretty(&new_manifest).context("failed to serialized manifest")?;
        std::fs::write(MANIFEST_PATH_STR, s).context("failed to write manifest file")?;

        return Ok(());
    }

    todo!("diffing `existing_manifest` and `new_manifest`");

    Ok(())
}
