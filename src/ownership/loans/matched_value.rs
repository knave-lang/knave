use super::holdings::Holdings;
use crate::types::Type;

#[derive(Clone, Copy)]
pub struct MatchedValue<'h> {
    pub ty: &'h Type,
    pub held: &'h Holdings,
}
