use super::slot_links::SlotLinks;
use super::slot_move::SlotMove;
use super::slot_path::SlotPath;
use super::slot_step::SlotStep;

#[derive(Debug, PartialEq, Eq)]
pub struct PartMoves {
    built: SlotLinks,
    read: SlotLinks,
}

impl PartMoves {
    pub fn everywhere() -> Self {
        Self::from(SlotLinks::everywhere())
    }

    pub fn in_place() -> Self {
        Self::from(SlotLinks::from(SlotMove::STAY))
    }

    pub fn out_of_the_first_argument() -> Self {
        let argument = SlotPath::TOP.step(SlotStep::Argument(0)).path();
        Self::from(SlotLinks::from(SlotMove::subtree(argument, SlotPath::TOP)))
    }

    pub fn built(&self) -> &SlotLinks {
        &self.built
    }

    pub fn read(&self) -> &SlotLinks {
        &self.read
    }

    pub fn building_also(self, outlived: impl IntoIterator<Item = SlotMove>) -> Self {
        let mut built = self.built;
        built.extend(outlived);
        Self { built, ..self }
    }
}

impl From<SlotLinks> for PartMoves {
    fn from(built: SlotLinks) -> Self {
        Self {
            read: built.reversed(),
            built,
        }
    }
}
