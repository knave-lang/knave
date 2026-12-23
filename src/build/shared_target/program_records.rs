use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{self, Path, PathBuf};
use std::process;
use std::time::SystemTime;

use super::directory_entries::DirectoryEntries;
use super::program_record::ProgramRecord;
use super::sweep_mark::SweepMark;
use crate::language::Language;

pub struct ProgramRecords {
    folder: PathBuf,
}

impl ProgramRecords {
    const FOLDER_SUFFIX: &str = "-programs";
    const UNFINISHED_PREFIX: &str = ".";
    const UNIT_SEPARATOR: &str = " ";

    pub fn under(target: &Path) -> Self {
        Self {
            folder: target.join(format!("{}{}", Language::NAME, Self::FOLDER_SUFFIX)),
        }
    }

    pub fn sweep_mark(&self) -> SweepMark {
        SweepMark::in_folder(&self.folder)
    }

    pub fn abandoned(&self) -> BTreeSet<String> {
        self.newest_first()
            .iter()
            .filter(|record| record.is_abandoned())
            .map(|record| record.program().to_string())
            .collect()
    }

    pub fn record_of(&self, program: &str, directory: &Path) -> ProgramRecord {
        self.read(program).unwrap_or_else(|| {
            let directory = path::absolute(directory).unwrap_or_else(|_| directory.to_path_buf());
            ProgramRecord::new(program.to_string(), directory, BTreeSet::new())
        })
    }

    pub fn newest_first(&self) -> Vec<ProgramRecord> {
        let mut files: Vec<(SystemTime, String)> = fs::read_dir(&self.folder)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path())))
            .map(|(used, path)| (used, DirectoryEntries::name_of(&path)))
            .filter(|(_, program)| !program.starts_with(Self::UNFINISHED_PREFIX))
            .collect();
        files.sort_unstable_by(|left, right| right.cmp(left));
        files
            .iter()
            .filter_map(|(_, program)| self.read(program))
            .collect()
    }

    pub fn save(&self, record: &ProgramRecord) -> io::Result<()> {
        fs::create_dir_all(&self.folder)?;
        let unfinished = self.folder.join(format!(
            "{}{}-{}",
            Self::UNFINISHED_PREFIX,
            process::id(),
            record.program()
        ));
        fs::write(&unfinished, Self::render(record))?;
        fs::rename(unfinished, self.folder.join(record.program()))
    }

    pub fn remove(&self, record: &ProgramRecord) {
        fs::remove_file(self.folder.join(record.program())).ok();
    }

    fn read(&self, program: &str) -> Option<ProgramRecord> {
        let text = fs::read_to_string(self.folder.join(program)).ok()?;
        let (units, directory) = text.split_once('\n')?;
        Some(ProgramRecord::new(
            program.to_string(),
            PathBuf::from(directory),
            units.split_whitespace().map(str::to_string).collect(),
        ))
    }

    fn render(record: &ProgramRecord) -> String {
        let units: Vec<&str> = record.units().iter().map(String::as_str).collect();
        format!(
            "{}\n{}",
            units.join(Self::UNIT_SEPARATOR),
            record.directory().display()
        )
    }
}
