use std::fs;
use std::io;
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
        let text = Self::text(path);
        let file_name = PathBuf::from(path.file_name().unwrap_or_default());
        let name = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let mut program = SubjectProgram::of_entry(name, file_name, text);
        program.files.extend(Self::modules(path));
        program.arguments = Self::arguments(path);
        program.stdin = Self::stdin(path);
        program
    }

    fn modules(path: &Path) -> Vec<(PathBuf, String)> {
        let directory = path.parent().unwrap_or(Path::new(""));
        (Self::entries(directory).into_iter())
            .filter(|entry| entry.is_dir())
            .flat_map(|folder| Self::sources_under(&folder))
            .map(|source| {
                let name =
                    (source.strip_prefix(directory)).expect("a module lies beside its fixture");
                (name.to_path_buf(), Self::text(&source))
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
        fs::read_dir(folder)
            .and_then(|entries| entries.map(|entry| Ok(entry?.path())).collect())
            .unwrap_or_else(|error| Self::unreadable(folder, &error))
    }

    fn arguments(path: &Path) -> Vec<String> {
        let sidecar = path.with_extension(Self::ARGUMENTS_EXTENSION);
        Self::present(&sidecar, fs::read_to_string(&sidecar))
            .map(|text| text.lines().map(str::to_string).collect())
            .unwrap_or_default()
    }

    fn stdin(path: &Path) -> Vec<u8> {
        let sidecar = path.with_extension(Self::STDIN_EXTENSION);
        Self::present(&sidecar, fs::read(&sidecar)).unwrap_or_default()
    }

    fn text(path: &Path) -> String {
        fs::read_to_string(path).unwrap_or_else(|error| Self::unreadable(path, &error))
    }

    fn present<T>(path: &Path, read: io::Result<T>) -> Option<T> {
        match read {
            Ok(held) => Some(held),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => Self::unreadable(path, &error),
        }
    }

    fn unreadable(path: &Path, error: &io::Error) -> ! {
        panic!("cannot read `{}` of a fixture: {error}", path.display())
    }
}

impl ProgramSource for FixtureList {
    fn programs(&self) -> Box<dyn Iterator<Item = SubjectProgram> + '_> {
        Box::new(self.paths.iter().map(|path| Self::program(path)))
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::FixtureList;
    use crate::program_source::ProgramSource;
    use crate::scratch_directory::ScratchDirectory;
    use crate::subject_program::SubjectProgram;

    struct FixtureFolder {
        directory: ScratchDirectory,
    }

    impl FixtureFolder {
        const NOT_TEXT: &[u8] = &[0xff];

        fn holding(files: &[(&str, &[u8])]) -> Self {
            let directory = ScratchDirectory::create().expect("a scratch directory");
            fs::create_dir(directory.path().join("shapes")).expect("a module folder");
            fs::write(directory.path().join("entry.knv"), "(defn main ())").expect("a fixture");
            for (name, bytes) in files {
                fs::write(directory.path().join(name), bytes).expect("a file of the fixture");
            }
            Self { directory }
        }

        fn program(&self) -> SubjectProgram {
            let list = FixtureList::new(vec![self.directory.path().join("entry.knv")]);
            list.programs().next().expect("the list holds the fixture")
        }
    }

    #[test]
    fn a_fixture_takes_the_modules_and_the_sidecars_beside_it() {
        let folder = FixtureFolder::holding(&[
            ("shapes/circle.knv", b"(def radius 1)"),
            ("entry.arguments", b"one\ntwo\n"),
            ("entry.stdin", FixtureFolder::NOT_TEXT),
        ]);
        let program = folder.program();
        let module = PathBuf::from("shapes/circle.knv");
        assert_eq!(program.text_of(&module), Some("(def radius 1)"));
        assert_eq!(program.arguments, ["one", "two"]);
        assert_eq!(program.stdin, FixtureFolder::NOT_TEXT);
    }

    #[test]
    fn a_fixture_without_sidecars_has_no_arguments_and_no_input() {
        let program = FixtureFolder::holding(&[]).program();
        assert!(program.arguments.is_empty());
        assert!(program.stdin.is_empty());
    }

    #[test]
    #[should_panic(expected = "shapes/circle.knv` of a fixture")]
    fn a_module_that_is_no_text_fails_with_its_path() {
        FixtureFolder::holding(&[("shapes/circle.knv", FixtureFolder::NOT_TEXT)]).program();
    }

    #[test]
    #[should_panic(expected = "entry.arguments` of a fixture")]
    fn an_arguments_file_that_is_no_text_fails_with_its_path() {
        FixtureFolder::holding(&[("entry.arguments", FixtureFolder::NOT_TEXT)]).program();
    }

    #[test]
    #[should_panic(expected = "entry.stdin` of a fixture")]
    fn an_input_that_cannot_be_read_fails_with_its_path() {
        let folder = FixtureFolder::holding(&[]);
        fs::create_dir(folder.directory.path().join("entry.stdin")).expect("a folder");
        folder.program();
    }

    #[test]
    #[should_panic(expected = "missing` of a fixture")]
    fn a_folder_that_cannot_be_listed_fails_with_its_path() {
        FixtureList::entries(&PathBuf::from("missing"));
    }
}
