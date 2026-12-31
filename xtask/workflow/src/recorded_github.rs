use std::collections::HashMap;

use serde_json::Value;

use crate::failure::WorkflowFailure;
use crate::github::GitHub;

#[derive(Default)]
pub struct RecordedGitHub {
    answers: HashMap<String, Value>,
}

impl RecordedGitHub {
    pub fn answering(mut self, path: &str, answer: &str) -> Self {
        let answer = serde_json::from_str(answer).expect("the recorded answer is JSON");
        self.answers.insert(path.to_string(), answer);
        self
    }
}

impl GitHub for RecordedGitHub {
    fn read(&self, path: &str, _query: &[(&str, &str)]) -> Result<Value, WorkflowFailure> {
        self.answers
            .get(path)
            .cloned()
            .ok_or_else(|| WorkflowFailure::new(format!("no answer is recorded for {path}")))
    }
}
