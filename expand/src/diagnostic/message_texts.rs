pub(super) trait MessageTexts {
    fn texts_mut(&mut self) -> Vec<&mut String>;
}
