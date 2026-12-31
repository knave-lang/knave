use super::SourceKind;

#[derive(Clone)]
pub struct SourceName {
    text: String,
    kind: SourceKind,
}

impl SourceName {
    pub fn of_file(text: String) -> Self {
        Self {
            text,
            kind: SourceKind::File,
        }
    }

    pub fn of_folder(text: String) -> Self {
        Self {
            text,
            kind: SourceKind::Folder,
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn kind(&self) -> SourceKind {
        self.kind
    }

    fn kind_of_text(text: &str) -> SourceKind {
        if text.starts_with('<') && text.ends_with('>') {
            SourceKind::Generated
        } else {
            SourceKind::File
        }
    }
}

impl From<String> for SourceName {
    fn from(text: String) -> Self {
        let kind = Self::kind_of_text(&text);
        Self { text, kind }
    }
}

impl From<&str> for SourceName {
    fn from(text: &str) -> Self {
        text.to_string().into()
    }
}

#[cfg(test)]
mod tests {
    use super::SourceName;
    use crate::source::SourceKind;

    struct NameFixture;

    impl NameFixture {
        fn kind_of(name: &str) -> SourceKind {
            SourceName::from(name.to_string()).kind()
        }
    }

    #[test]
    fn a_name_in_angle_brackets_is_generated() {
        assert_eq!(NameFixture::kind_of("<tests>"), SourceKind::Generated);
    }

    #[test]
    fn every_other_name_is_a_file() {
        for name in ["src/main.knv", "<main.knv", "main>", "src/"] {
            assert_eq!(NameFixture::kind_of(name), SourceKind::File);
        }
    }

    #[test]
    fn a_file_is_a_file_whatever_its_name() {
        for name in ["src/main.knv", "<main>"] {
            let file = SourceName::of_file(name.to_string());
            assert_eq!(file.kind(), SourceKind::File);
            assert_eq!(file.text(), name);
        }
    }

    #[test]
    fn a_folder_is_a_folder_whatever_its_name() {
        for name in ["src/", "src", "<src>"] {
            let folder = SourceName::of_folder(name.to_string());
            assert_eq!(folder.kind(), SourceKind::Folder);
            assert_eq!(folder.text(), name);
        }
    }
}
