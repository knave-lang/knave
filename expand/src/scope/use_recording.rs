#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum UseRecording {
    #[default]
    Recorded,
    Ignored,
}
