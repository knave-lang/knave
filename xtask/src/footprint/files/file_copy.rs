use std::fs;
use std::path::Path;

use crate::failure::TaskFailure;

pub struct FileCopy<'a> {
    source: &'a Path,
    target: &'a Path,
}

impl<'a> FileCopy<'a> {
    pub fn new(source: &'a Path, target: &'a Path) -> Self {
        Self { source, target }
    }

    pub fn write(&self) -> Result<(), TaskFailure> {
        fs::copy(self.source, self.target)
            .map(drop)
            .map_err(|error| {
                TaskFailure::new(format!(
                    "cannot copy `{}` to `{}`: {error}",
                    self.source.display(),
                    self.target.display()
                ))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::temporary_repository::TemporaryRepository;

    #[test]
    fn a_failed_write_names_both_files() {
        let files = TemporaryRepository::outside_git("footprint-file-copy");
        files.write("main.knv", "");
        let source = files.root().join("main.knv");
        let target = files.root().join("missing/main.knv");
        let failure = FileCopy::new(&source, &target).write().unwrap_err();
        for path in [source, target] {
            let message = failure.to_string();
            assert!(message.contains(path.to_str().unwrap()), "{message}");
        }
    }
}
