pub(super) trait MessageTexts {
    fn hold_a_placed_name(&self) -> bool;

    fn texts_mut(&mut self) -> Vec<&mut String>;
}
