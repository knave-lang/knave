use super::held_reads::HeldReads;
use crate::ownership::CarriedType;

#[derive(Clone, PartialEq, Eq)]
pub struct HeldValue {
    pub carried: CarriedType,
    pub reads: HeldReads,
}

impl HeldValue {
    pub fn anywhere() -> Self {
        Self::everywhere(CarriedType::Whole)
    }

    pub fn everywhere(carried: CarriedType) -> Self {
        Self {
            carried,
            reads: HeldReads::Everywhere,
        }
    }

    pub fn joined(&self, other: Self) -> Self {
        Self {
            reads: self.reads.joined(&other.reads),
            carried: self.carried.clone().merged(other.carried),
        }
    }
}
