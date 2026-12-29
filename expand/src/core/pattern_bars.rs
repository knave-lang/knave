#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct PatternBars {
    pub starts_the_pattern: bool,
    pub separates_alternatives: bool,
}
