use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{self, Path, PathBuf};
use std::process;
use std::time::SystemTime;

use super::directory_entries::DirectoryEntries;
use super::program_name::ProgramName;
use super::program_record::ProgramRecord;
use super::shared_path::SharedPath;
use super::sweep_mark::SweepMark;
use crate::language::Language;

pub struct ProgramRecords {
    folder: PathBuf,
}

impl ProgramRecords {
    const FOLDER_SUFFIX: &str = "-programs";
    const UNFINISHED_PREFIX: &str = ".";
    const NAME_SEPARATOR: &str = " ";

    pub fn under(target: &Path) -> Self {
        Self {
            folder: target.join(format!("{}{}", Language::NAME, Self::FOLDER_SUFFIX)),
        }
    }

    pub fn sweep_mark(&self) -> SweepMark {
        SweepMark::in_folder(&self.folder)
    }

    pub fn record_of(&self, program: &ProgramName, directory: &Path) -> ProgramRecord {
        self.read(program).unwrap_or_else(|| {
            let directory = path::absolute(directory).unwrap_or_else(|_| directory.to_path_buf());
            ProgramRecord::new(program.clone(), directory, BTreeSet::new())
        })
    }

    pub fn newest_first(&self) -> Vec<ProgramRecord> {
        let mut files: Vec<(SystemTime, String)> = DirectoryEntries::of(&self.folder)
            .iter()
            .filter_map(|path| Some((SharedPath::modified(path)?, SharedPath::name_of(path))))
            .filter(|(_, file_name)| !file_name.starts_with(Self::UNFINISHED_PREFIX))
            .collect();
        files.sort_unstable_by(|left, right| right.cmp(left));
        files
            .iter()
            .filter_map(|(_, file_name)| self.read(&ProgramName::parse(file_name)?))
            .collect()
    }

    pub fn time_of(&self, record: &ProgramRecord) -> Option<SystemTime> {
        SharedPath::modified(&self.file_of(record.program()))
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
        fs::rename(unfinished, self.file_of(record.program()))
    }

    pub fn remove(&self, record: &ProgramRecord) {
        fs::remove_file(self.file_of(record.program())).ok();
    }

    fn read(&self, program: &ProgramName) -> Option<ProgramRecord> {
        let text = fs::read_to_string(self.file_of(program)).ok()?;
        let (names, directory) = text.split_once('\n')?;
        Some(ProgramRecord::new(
            program.clone(),
            PathBuf::from(directory),
            names.split_whitespace().map(str::to_string).collect(),
        ))
    }

    fn file_of(&self, program: &ProgramName) -> PathBuf {
        self.folder.join(program.to_string())
    }

    fn render(record: &ProgramRecord) -> String {
        let names: Vec<&str> = record.output_names().iter().map(String::as_str).collect();
        format!(
            "{}\n{}",
            names.join(Self::NAME_SEPARATOR),
            record.directory().display()
        )
    }
}
