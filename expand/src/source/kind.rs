#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceKind {
    File,
    Folder,
    Generated,
}

impl SourceKind {
    pub const FOLDER_SUFFIX: char = '/';

    pub(super) fn of_name(name: &str) -> Self {
        if name.ends_with(Self::FOLDER_SUFFIX) {
            Self::Folder
        } else if name.starts_with('<') && name.ends_with('>') {
            Self::Generated
        } else {
            Self::File
        }
    }
}

#[cfg(test)]
mod tests {
    use super::SourceKind;

    #[test]
    fn a_name_that_ends_with_a_slash_is_a_folder() {
        assert_eq!(SourceKind::of_name("src/"), SourceKind::Folder);
    }

    #[test]
    fn a_name_in_angle_brackets_is_generated() {
        assert_eq!(SourceKind::of_name("<tests>"), SourceKind::Generated);
    }

    #[test]
    fn every_other_name_is_a_file() {
        for name in ["src/main.knv", "<main.knv", "main>"] {
            assert_eq!(SourceKind::of_name(name), SourceKind::File);
        }
    }
}
