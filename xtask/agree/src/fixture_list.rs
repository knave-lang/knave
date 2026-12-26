use std::fs;
use std::path::{Path, PathBuf};

use crate::program_source::ProgramSource;
use crate::subject_program::SubjectProgram;

pub struct FixtureList {
    paths: Vec<PathBuf>,
}

impl FixtureList {
    const ARGUMENTS_EXTENSION: &str = "arguments";
    const STDIN_EXTENSION: &str = "stdin";

    pub fn new(paths: Vec<PathBuf>) -> Self {
        Self { paths }
    }

    fn program(path: &Path) -> SubjectProgram {
        let text = fs::read_to_string(path).unwrap_or_else(|error| {
            panic!("cannot read the fixture `{}`: {error}", path.display())
        });
        let file_name = PathBuf::from(path.file_name().unwrap_or_default());
        let name = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let mut program = SubjectProgram::of_entry(name, file_name, text);
        program.files.extend(Self::modules(path));
        program.arguments = Self::arguments(path);
        program.stdin = fs::read(path.with_extension(Self::STDIN_EXTENSION)).unwrap_or_default();
        program
    }

    fn modules(path: &Path) -> Vec<(PathBuf, String)> {
        let directory = path.parent().unwrap_or(Path::new(""));
        (Self::entries(directory).into_iter())
            .filter(|entry| entry.is_dir())
            .flat_map(|folder| Self::sources_under(&folder))
            .filter_map(|source| {
                let name = source.strip_prefix(directory).ok()?.to_path_buf();
                Some((name, fs::read_to_string(&source).ok()?))
            })
            .collect()
    }

    fn sources_under(folder: &Path) -> Vec<PathBuf> {
        (Self::entries(folder).into_iter())
            .flat_map(|entry| {
                if entry.is_dir() {
                    Self::sources_under(&entry)
                } else {
                    vec![entry]
                }
            })
            .collect()
    }

    fn entries(folder: &Path) -> Vec<PathBuf> {
        (fs::read_dir(folder).into_iter().flatten().flatten())
            .map(|entry| entry.path())
            .collect()
    }

    fn arguments(path: &Path) -> Vec<String> {
        fs::read_to_string(path.with_extension(Self::ARGUMENTS_EXTENSION))
            .map(|text| text.lines().map(str::to_string).collect())
            .unwrap_or_default()
    }
}

impl ProgramSource for FixtureList {
    fn programs(&self) -> Box<dyn Iterator<Item = SubjectProgram> + '_> {
        Box::new(self.paths.iter().map(|path| Self::program(path)))
    }
}
