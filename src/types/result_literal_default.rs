use rustc_hash::FxHashSet;

use super::pasted_type::PastedType;
use crate::core::BindingId;

#[derive(Clone)]
pub struct ResultLiteralDefault {
    pub function: String,
    pub default: String,
    pub uses: Vec<PastedType>,
    pub signature: PastedType,
    pub users_of_other_types: FxHashSet<BindingId>,
}
