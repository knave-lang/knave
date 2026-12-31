use super::path_key::PathKey;
use super::saved_texts::{SavedTexts, SavedTextsBuilder};

#[derive(serde::Serialize)]
pub struct ModulePathBytes {
    paths: SavedTextsBuilder,
}

impl ModulePathBytes {
    pub fn of<'a>(texts: impl ExactSizeIterator<Item = &'a str>) -> Self {
        let mut paths = SavedTextsBuilder::for_count(texts.len());
        for text in texts {
            paths.add(PathKey::new(text));
        }
        Self { paths }
    }
}

#[derive(Clone, Copy, Default, serde::Deserialize)]
#[serde(bound(deserialize = "'de: 'static"))]
pub struct SavedModulePaths {
    paths: SavedTexts,
}

impl SavedModulePaths {
    pub fn position(&self, path: &str) -> Option<usize> {
        self.paths.position(PathKey::new(path))
    }

    pub fn path(&self, position: usize) -> &'static str {
        self.paths.text(position)
    }

    pub fn count(&self) -> usize {
        self.paths.count()
    }
}

#[cfg(test)]
mod tests {
    use super::{ModulePathBytes, SavedModulePaths};

    struct PathsFixture;

    impl PathsFixture {
        const PATHS: [&str; 3] = ["prelude", "prelude/option", "prelude/internal/macros"];

        fn saved() -> SavedModulePaths {
            let bytes = postcard::to_allocvec(&ModulePathBytes::of(Self::PATHS.into_iter()))
                .expect("the paths save");
            postcard::from_bytes(bytes.leak()).expect("the paths load")
        }
    }

    #[test]
    fn a_saved_path_is_found_at_its_position() {
        let saved = PathsFixture::saved();
        for (position, path) in PathsFixture::PATHS.into_iter().enumerate() {
            assert_eq!(saved.position(path), Some(position));
            assert_eq!(saved.path(position), path);
        }
        assert_eq!(saved.count(), PathsFixture::PATHS.len());
        assert_eq!(saved.position("prelude/result"), None);
    }
}
