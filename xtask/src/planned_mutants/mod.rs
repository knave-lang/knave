use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

use serde_json::{Value, json};

use crate::temporary_repository::TemporaryRepository;
use crate::workspace::WorkspaceFixture;

struct PlannedMutants {
    checkout: TemporaryRepository,
    runner: TemporaryRepository,
}

impl PlannedMutants {
    const SCRIPT: &str = ".github/mutation/plan-manifest.sh";
    const STUBS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/planned_mutants");
    const SOURCE: &str = "src/lib.rs";
    const MANIFEST: &str = "manifest.json";
    const RUN: &str = r#"
        export COMMIT=$(git rev-parse HEAD) PATH=$STUBS:$PATH
        export MANIFEST=$(gzip -c "$RUNNER_TEMP/manifest.json" | base64)
        exec bash "$SCRIPT"
    "#;

    fn new(name: &str) -> Self {
        let checkout = TemporaryRepository::initialized(&format!("{name}-checkout"));
        checkout.write(Self::SOURCE, "const LIMIT: u8 = 1;\n");
        checkout.commit_all();
        Self {
            checkout,
            runner: TemporaryRepository::outside_git(&format!("{name}-runner")),
        }
    }

    fn plan(&self, count: usize) -> Output {
        let mutants: Vec<Value> = (0..count).map(Self::mutant).collect();
        self.runner
            .write(Self::MANIFEST, &Value::from(mutants).to_string());
        let runner = self.runner.root();
        Command::new("bash")
            .args(["-c", Self::RUN])
            .current_dir(self.checkout.root())
            .env("STUBS", Self::STUBS)
            .env(
                "SCRIPT",
                WorkspaceFixture::repository_root().join(Self::SCRIPT),
            )
            .env("RUNNER_TEMP", runner)
            .env("MUTANTS", self.mutants_directory())
            .env("GITHUB_OUTPUT", runner.join("output"))
            .env("GITHUB_REPOSITORY", "a/b")
            .env("GITHUB_REF", "refs/heads/topic")
            .env("GITHUB_RUN_NUMBER", "1")
            .env("DEFAULT_BRANCH", "main")
            .env("PULL_REQUEST", "7")
            .env("TEST_SECONDS", "300")
            .env("SHARDS", "3")
            .output()
            .expect("bash runs")
    }

    fn mutant(position: usize) -> Value {
        json!({
            "name": format!("limit {position}"),
            "file": Self::SOURCE,
            "old": "= 1;",
            "new": "= 2;",
            "tests": [["--lib"]],
        })
    }

    fn count(&self) -> usize {
        fs::read_dir(self.mutants_directory()).map_or(0, Iterator::count)
    }

    fn mutants_directory(&self) -> PathBuf {
        self.runner.root().join("mutants")
    }
}

#[test]
fn a_manifest_of_20_mutants_is_planned() {
    let mutants = PlannedMutants::new("mutants-at-limit");
    let output = mutants.plan(20);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(mutants.count(), 20);
}

#[test]
fn a_manifest_of_21_mutants_is_refused() {
    let mutants = PlannedMutants::new("mutants-over-limit");
    let output = mutants.plan(21);
    assert!(!output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "::error::The manifest holds 21 mutants, but a pull request has at most 20. \
         Pick them as the Mutants section of docs/pull-requests.md says.\n"
    );
    assert_eq!(mutants.count(), 0);
}
