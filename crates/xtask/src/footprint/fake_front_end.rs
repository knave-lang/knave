use std::path::Path;

use super::front_end::FrontEnd;
use crate::temporary_repository::TemporaryRepository;

pub struct FakeFrontEnd {
    files: TemporaryRepository,
}

impl FakeFrontEnd {
    const EXECUTABLE: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/fixtures/footprint/front-end.sh"
    );

    pub fn new(name: &str) -> Self {
        Self {
            files: TemporaryRepository::outside_git(name),
        }
    }

    pub fn front_end(&self) -> FrontEnd {
        FrontEnd::new(Self::EXECUTABLE.into())
    }

    pub fn directory(&self) -> &Path {
        self.files.root()
    }
}
