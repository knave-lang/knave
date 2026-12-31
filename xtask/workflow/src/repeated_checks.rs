use std::path::PathBuf;
use std::process::ExitCode;

use clap::Args;
use serde_json::Value;

use crate::failure::WorkflowFailure;
use crate::github::{GhProgram, GitHub};
use crate::job_outputs::JobOutputs;

#[derive(Args)]
pub struct RepeatedChecksTask {
    #[arg(long, env = "GITHUB_REPOSITORY")]
    repository: String,
    #[arg(long, env = "PUSHED_COMMIT")]
    commit: String,
    #[arg(long, env = "TESTED_TREE_PREFIX")]
    artifact_prefix: String,
    #[arg(long, env = "GITHUB_OUTPUT")]
    outputs: PathBuf,
}

impl RepeatedChecksTask {
    const OUTPUT: &str = "repeated";

    pub fn run(self) -> Result<ExitCode, WorkflowFailure> {
        let github = GhProgram::new(self.repository);
        let checks = RepeatedChecks::new(&github, &self.artifact_prefix);
        let passing_run = checks.passing_run_of_same_tree(&self.commit)?;
        match &passing_run {
            Some(run) => println!("Skip the repeated checks: run {run} passed on the same tree."),
            None => println!("Run every check: no passing run tested the same tree."),
        }
        let repeated = passing_run.is_some().to_string();
        JobOutputs::new(self.outputs).write(Self::OUTPUT, &repeated)?;
        Ok(ExitCode::SUCCESS)
    }
}

struct RepeatedChecks<'a> {
    github: &'a dyn GitHub,
    artifact_prefix: &'a str,
}

impl<'a> RepeatedChecks<'a> {
    const CHECKS_WORKFLOW: &'static str = ".github/workflows/ci.yml";

    fn new(github: &'a dyn GitHub, artifact_prefix: &'a str) -> Self {
        Self {
            github,
            artifact_prefix,
        }
    }

    fn passing_run_of_same_tree(&self, commit: &str) -> Result<Option<u64>, WorkflowFailure> {
        let pushed = self.github.read(&format!("git/commits/{commit}"), &[])?;
        let Some(merge) = MergedPullRequest::of(&pushed) else {
            return Ok(None);
        };
        for run in self.runs_that_tested(&merge)? {
            if self.is_passing_pull_request_run(run)? {
                return Ok(Some(run));
            }
        }
        Ok(None)
    }

    fn runs_that_tested(&self, merge: &MergedPullRequest) -> Result<Vec<u64>, WorkflowFailure> {
        let artifact = format!("{}{}", self.artifact_prefix, merge.tree);
        let query = [("name", artifact.as_str()), ("per_page", "100")];
        let listing = self.github.read("actions/artifacts", &query)?;
        let artifacts = listing["artifacts"].as_array().into_iter().flatten();
        Ok(artifacts
            .map(|artifact| &artifact["workflow_run"])
            .filter(|run| run["head_sha"] == merge.head)
            .filter(|run| run["head_repository_id"] == run["repository_id"])
            .filter_map(|run| run["id"].as_u64())
            .collect())
    }

    fn is_passing_pull_request_run(&self, run: u64) -> Result<bool, WorkflowFailure> {
        let run = self.github.read(&format!("actions/runs/{run}"), &[])?;
        Ok(run["event"] == "pull_request"
            && run["path"] == Self::CHECKS_WORKFLOW
            && run["status"] == "completed"
            && run["conclusion"] == "success")
    }
}

struct MergedPullRequest {
    tree: String,
    head: String,
}

impl MergedPullRequest {
    fn of(commit: &Value) -> Option<Self> {
        let [_, head] = commit["parents"].as_array()?.as_slice() else {
            return None;
        };
        Some(Self {
            tree: commit["tree"]["sha"].as_str()?.to_string(),
            head: head["sha"].as_str()?.to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::RepeatedChecks;
    use crate::recorded_github::RecordedGitHub;

    struct PushedMerge;

    impl PushedMerge {
        const COMMIT: &'static str = include_str!("../fixtures/merge-commit.json");
        const ARTIFACTS: &'static str = include_str!("../fixtures/tested-tree-artifacts.json");
        const PASSED: &'static str = include_str!("../fixtures/passed-run.json");

        fn passing_run_when_run_is(run: &str) -> Option<u64> {
            let github = RecordedGitHub::default()
                .answering("git/commits/pushed", Self::COMMIT)
                .answering("actions/artifacts", Self::ARTIFACTS)
                .answering("actions/runs/7", run);
            RepeatedChecks::new(&github, "tested-tree-")
                .passing_run_of_same_tree("pushed")
                .expect("every answer is recorded")
        }
    }

    #[test]
    fn a_passing_run_of_the_same_tree_repeats_the_checks() {
        assert_eq!(
            PushedMerge::passing_run_when_run_is(PushedMerge::PASSED),
            Some(7)
        );
    }

    #[test]
    fn a_failed_run_repeats_nothing() {
        let failed = PushedMerge::PASSED.replace("success", "failure");
        assert_eq!(PushedMerge::passing_run_when_run_is(&failed), None);
    }

    #[test]
    fn a_failed_read_is_a_failure() {
        let github = RecordedGitHub::default();
        let checks = RepeatedChecks::new(&github, "tested-tree-");
        assert!(checks.passing_run_of_same_tree("pushed").is_err());
    }
}
