use super::judgement::Judgement;
use super::passage::Passage;

#[derive(Clone, Copy)]
pub(super) struct FoundBorrow {
    pub passage: Passage,
    pub judgement: Judgement,
}

impl FoundBorrow {
    pub(super) fn certain(judgement: Judgement) -> Self {
        Self {
            passage: Passage::Certain,
            judgement,
        }
    }
}
