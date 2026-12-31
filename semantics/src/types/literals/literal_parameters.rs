#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::types) enum LiteralParameters {
    Default,
    #[default]
    KeepPinnableOpen,
    KeepEveryOneOpen,
}
