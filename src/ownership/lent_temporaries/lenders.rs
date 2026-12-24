use crate::ownership::call_result_sources::CallResultSources;
use crate::ownership::held_parts::HeldParts;
use crate::ownership::promoted_constants::PromotedConstants;
use crate::types::TypedProgram;
use crate::types::owners::BuiltParts;

pub struct Lenders<'p> {
    pub program: &'p TypedProgram,
    pub sources: CallResultSources<'p>,
    pub holders: HeldParts<'p>,
    pub parts: &'p BuiltParts<'p>,
    pub constants: PromotedConstants<'p>,
}
