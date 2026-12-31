use std::fs;
use std::path::{Path, PathBuf};

use clap::Args;

use super::history::BenchHistory;
use super::method::MeasurementMethod;
use super::output_file::OutputFile;
use crate::failure::TaskFailure;
use crate::git::Git;

#[derive(Args)]
pub struct RecallOptions {
    commit: String,
    #[arg(long, help = "The notes ref that holds the history")]
    notes_ref: String,
    #[arg(long, help = "Write the recalled results to this file for `compare`")]
    save: PathBuf,
}

impl RecallOptions {
    pub fn recall(&self, root: &Path) -> Result<String, TaskFailure> {
        let method_key = MeasurementMethod::new(Git::new(root)).key()?;
        let results = BenchHistory::new(Git::new(root), &self.notes_ref)
            .note_of(&self.commit)?
            .recall(&method_key)?;
        OutputFile::new(&self.save).write_with(|path| fs::write(path, results))?;
        Ok(format!(
            "recalled the results of `{}` into `{}`\n",
            self.commit,
            self.save.display()
        ))
    }
}
