use std::collections::HashMap;
use std::io::Write;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;

use anyhow::Context;
use anyhow::bail;
use serde::Deserialize;
use serde::Serialize;
use tempfile::TempDir;
use wdl::grammar::SupportedVersion;
use which::which;

use crate::manifest::SpecResults;

/// Path to the built `sprocket` binary.
fn sprocket_binary_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("target")
        .join("release")
        .join("sprocket")
}

/// The status of a test run.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub enum Status {
    /// The test succeeded.
    Passed,
    /// The test failed.
    Failed,
    /// The test was skipped.
    Skipped,
}

/// The results of a single test.
#[derive(Deserialize, Serialize, Debug)]
pub struct Test {
    /// The filename of the test.
    filename: String,
    /// The result of the run.
    #[serde(flatten)]
    result: TestResult,
}

#[derive(Deserialize, Serialize, Debug)]
pub struct TestResult {
    /// The status of the test run.
    status: Status,
    #[serde(default)]
    reason: Option<String>,
}

/// A workspace for `spectool` runs.
pub struct Workspace(TempDir);

impl Workspace {
    /// Create a new `spectool` workspace.
    pub fn new() -> anyhow::Result<Self> {
        tempfile::tempdir().map(Self).map_err(Into::into)
    }

    /// The base path of the workspace dir.
    fn path(&self) -> &Path {
        self.0.path()
    }

    fn output_dir(&self) -> PathBuf {
        self.path().join("out")
    }

    fn spec_repo_path(&self) -> PathBuf {
        self.path().join("wdl")
    }

    /// Run `spectool` against the given `spec` version.
    pub fn run(
        &self,
        spec: SupportedVersion,
        commit_hash: Option<String>,
    ) -> anyhow::Result<SpecResults> {
        let spectool =
            which("spectool").context("failed to find `spectool` binary (is it installed?)")?;

        let output_dir = self.output_dir().join(spec.to_string());

        let mut command = Command::new(spectool);

        command
            .arg("test")
            .arg("--format=full")
            .args(["--branch", &format!("wdl-{spec}")]);

        if let Some(commit) = commit_hash.clone() {
            command.args(["--commit", &commit.to_string()]);
        }

        let output = command
            .arg(format!(
                "\"{sprocket} run ~{{path}} ~{{input}} -t ~{{target}} -o {tmp} --index-on \
                 ~{{target}}\"",
                sprocket = sprocket_binary_path().display(),
                tmp = output_dir.display()
            ))
            .args([
                "--output-file",
                "/tmp/out/index/~{target}/outputs.json",
                "--all-capabilities",
                "-s",
            ])
            .arg(self.spec_repo_path())
            .output()?;

        if !output.status.success() {
            std::io::stderr().write_all(&output.stderr)?;
            bail!("failed to run `spectool`");
        }

        let output: HashMap<String, TestResult> =
            serde_json::from_slice(&output.stdout).context("failed to parse `spectool` output")?;

        let results = output
            .into_iter()
            .map(|(filename, result)| Test { filename, result })
            .collect();

        let commit_hash_str = match commit_hash {
            Some(hash) => hash.to_string(),
            None => {
                let repo = git2::Repository::open(self.spec_repo_path())
                    .context("failed to open repo")?;
                let head = repo
                    .head()
                    .and_then(|head| head.peel_to_commit())
                    .context("failed to resolve HEAD")?;

                head.id().to_string()
            }
        };

        Ok(SpecResults {
            spec_version: spec,
            commit_hash: commit_hash_str,
            results,
        })
    }
}
