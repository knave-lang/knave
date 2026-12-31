use super::use_mark::UseMark;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum UseRecording {
    #[default]
    Recorded,
    Ignored,
}

impl UseRecording {
    pub(super) fn record(self, mark: &UseMark) {
        if self == Self::Recorded {
            mark.mark();
        }
    }
}
