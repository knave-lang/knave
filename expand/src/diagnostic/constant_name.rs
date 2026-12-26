pub(super) struct ConstantName(&'static str);

impl ConstantName {
    const WORD_SEPARATOR: char = '_';
    const DISPLAY_SEPARATOR: &str = " ";

    pub(super) fn new(constant: &'static str) -> Self {
        Self(constant)
    }

    pub(super) fn in_words(&self) -> String {
        self.0
            .replace(Self::WORD_SEPARATOR, Self::DISPLAY_SEPARATOR)
            .to_lowercase()
    }
}
