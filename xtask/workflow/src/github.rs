use std::process::Command;

use serde_json::Value;

use crate::failure::WorkflowFailure;

pub trait GitHub {
    fn read(&self, path: &str, query: &[(&str, &str)]) -> Result<Value, WorkflowFailure>;
}

pub struct GhProgram {
    repository: String,
}

impl GhProgram {
    const NAME: &str = "gh";

    pub fn new(repository: String) -> Self {
        Self { repository }
    }

    fn arguments(&self, path: &str, query: &[(&str, &str)]) -> Vec<String> {
        let address = format!("repos/{}/{path}", self.repository);
        let fields = query
            .iter()
            .flat_map(|(key, value)| ["-f".to_string(), format!("{key}={value}")]);
        ["api", "--method", "GET", &address]
            .map(String::from)
            .into_iter()
            .chain(fields)
            .collect()
    }
}

impl GitHub for GhProgram {
    fn read(&self, path: &str, query: &[(&str, &str)]) -> Result<Value, WorkflowFailure> {
        let output = Command::new(Self::NAME)
            .args(self.arguments(path, query))
            .output()
            .map_err(|error| WorkflowFailure::new(format!("cannot run `gh`: {error}")))?;
        if !output.status.success() {
            let reason = String::from_utf8_lossy(&output.stderr);
            return Err(WorkflowFailure::new(format!(
                "cannot read {path}: {reason}"
            )));
        }
        serde_json::from_slice(&output.stdout)
            .map_err(|error| WorkflowFailure::new(format!("cannot parse {path}: {error}")))
    }
}

#[cfg(test)]
mod tests {
    use super::GhProgram;

    #[test]
    fn a_read_names_the_repository_and_each_field() {
        let gh = GhProgram::new("knave-lang/knave".to_string());
        assert_eq!(
            gh.arguments("actions/artifacts", &[("name", "tested-tree-1")]),
            [
                "api",
                "--method",
                "GET",
                "repos/knave-lang/knave/actions/artifacts",
                "-f",
                "name=tested-tree-1"
            ]
        );
    }
}
