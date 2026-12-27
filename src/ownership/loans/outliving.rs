use crate::types::{GenericId, Lifetime};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outliving {
    Lifetime(Lifetime),
    Generic(GenericId),
}
