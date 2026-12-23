#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum LiteralParameters {
    Default,
    #[default]
    KeepOpen,
    KeepReadsOpen,
}
