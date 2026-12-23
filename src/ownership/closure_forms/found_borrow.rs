use super::judgement::Judgement;
use super::passage::Passage;

#[derive(Clone, Copy)]
pub(super) struct FoundBorrow {
    pub passage: Passage,
    pub judgement: Judgement,
}
