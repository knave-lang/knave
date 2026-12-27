#[derive(Clone, Copy)]
pub(super) struct Judgement {
    pub is_short: bool,
    pub lends_only_short: bool,
}

impl From<bool> for Judgement {
    fn from(is_short: bool) -> Self {
        Self {
            is_short,
            lends_only_short: is_short,
        }
    }
}
