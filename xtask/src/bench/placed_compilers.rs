use std::fs;
use std::path::{Path, PathBuf};

use super::output_file::OutputFile;
use crate::failure::TaskFailure;

pub struct PlacedCompilers {
    plain: PathBuf,
    counting: PathBuf,
}

impl PlacedCompilers {
    const PLAIN: &'static str = "target/bench/compiler/front-end";
    const COUNTING: &'static str = "target/bench/compiler/counting-front-end";

    pub fn within(root: &Path) -> Self {
        Self {
            plain: root.join(Self::PLAIN),
            counting: root.join(Self::COUNTING),
        }
    }

    pub fn place_plain(&self, built: &Path) -> Result<PathBuf, TaskFailure> {
        Self::place(built, &self.plain)
    }

    pub fn place_counting(&self, built: &Path) -> Result<PathBuf, TaskFailure> {
        Self::place(built, &self.counting)
    }

    pub fn plain(&self) -> Result<PathBuf, TaskFailure> {
        Self::existing(&self.plain)
    }

    pub fn counting(&self) -> Result<PathBuf, TaskFailure> {
        Self::existing(&self.counting)
    }

    fn place(built: &Path, placed: &Path) -> Result<PathBuf, TaskFailure> {
        OutputFile::new(placed).write_with(|path| fs::copy(built, path))?;
        Ok(placed.to_path_buf())
    }

    fn existing(placed: &Path) -> Result<PathBuf, TaskFailure> {
        match placed.is_file() {
            true => Ok(placed.to_path_buf()),
            false => Err(TaskFailure::new(format!(
                "`{}` does not exist. Run `cargo xtask bench measure`, which builds it.",
                placed.display()
            ))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct PlacedFixture {
        root: PathBuf,
    }

    impl PlacedFixture {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir().join(format!("xtask-{name}-{}", std::process::id()));
            fs::create_dir_all(&root).unwrap();
            Self { root }
        }

        fn built(&self, text: &str) -> PathBuf {
            let built = self.root.join("built");
            fs::write(&built, text).unwrap();
            built
        }
    }

    impl Drop for PlacedFixture {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.root).ok();
        }
    }

    #[test]
    fn finds_each_compiler_where_it_was_placed() {
        let fixture = PlacedFixture::new("placed-compilers");
        let compilers = PlacedCompilers::within(&fixture.root);
        compilers.place_plain(&fixture.built("plain")).unwrap();
        compilers
            .place_counting(&fixture.built("counting"))
            .unwrap();
        let plain = fs::read_to_string(compilers.plain().unwrap()).unwrap();
        let counting = fs::read_to_string(compilers.counting().unwrap()).unwrap();
        assert_eq!([plain, counting], ["plain", "counting"]);
    }

    #[test]
    fn names_the_command_that_builds_a_missing_compiler() {
        let fixture = PlacedFixture::new("missing-compilers");
        let compilers = PlacedCompilers::within(&fixture.root);
        for missing in [compilers.plain(), compilers.counting()] {
            let failure = missing.unwrap_err().to_string();
            assert!(failure.contains("`cargo xtask bench measure`"), "{failure}");
        }
    }
}
