use super::HeldLocals;
use crate::ownership::CarriedType;

pub struct HeldBorrow<'h> {
    pub carried: CarriedType,
    pub held: &'h HeldLocals,
}
