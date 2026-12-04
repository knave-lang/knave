use super::crate_name::CrateName;
use crate::build::{CargoTargetKind, DirectoryHash};

#[derive(Clone, Copy)]
pub enum BuiltCrate<'n> {
    Program(&'n str),
    Library,
}

impl BuiltCrate<'_> {
    pub fn kind(self) -> CargoTargetKind {
        match self {
            Self::Program(_) => CargoTargetKind::Bin,
            Self::Library => CargoTargetKind::Lib,
        }
    }

    pub fn target_name(self, project_name: &str, directory: &DirectoryHash) -> String {
        match self {
            Self::Program(name_stem) => self.kind().target_name(name_stem, directory),
            Self::Library => {
                let name = self.kind().target_name(project_name, directory);
                CrateName::of_project(&name).as_str().to_string()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::BuiltCrate;
    use crate::build::DirectoryHash;

    #[test]
    fn a_library_target_name_is_a_rust_identifier() {
        let hash = DirectoryHash::of(Path::new("/work/target/knave/demo-shelf/libdemo_shelf"));
        assert_eq!(
            BuiltCrate::Library.target_name("demo-shelf", &hash),
            format!("demo_shelf_{hash}")
        );
    }

    #[test]
    fn a_program_target_name_keeps_its_name_stem() {
        let hash = DirectoryHash::of(Path::new("/work/target/knave/demo"));
        assert_eq!(
            BuiltCrate::Program("demo-tool").target_name("demo", &hash),
            format!("demo-tool-{hash}")
        );
    }
}
