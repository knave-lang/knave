use crate::diagnostic::CodeStage;
use crate::reader::{Form, Reader};
use crate::source::SourceMap;

pub struct LintDefaultEntries;

impl LintDefaultEntries {
    pub fn completed_notes(entries: &str, level: &str) -> Vec<Form> {
        let mut sources = SourceMap::default();
        let source = sources.add("lint", Self::completed(entries, level));
        Reader::new(sources.file(source))
            .read()
            .expect("the lint defaults read")
    }

    pub fn completed(entries: &str, level: &str) -> String {
        CodeStage::LINTS
            .names()
            .iter()
            .filter(|lint| !entries.contains(&format!("({lint} ")))
            .fold(entries.to_string(), |completed, lint| {
                format!("{completed} ({lint} {level})")
            })
    }
}
