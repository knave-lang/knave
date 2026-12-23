use rustc_hash::FxHashSet;

use super::macro_facts::MacroFacts;
use super::structural_uses::{StructuralUse, StructuralUses};
use super::template_clauses::TemplateClauses;
use super::templates::TemplateBorrows;
use super::type_text::TypeTexts;
use super::typed::ClosureType;
use crate::core::BindingId;
use crate::diagnostic::Diagnostics;

pub(super) struct TypingRecords {
    pub(super) closure_types: Vec<ClosureType>,
    pub(super) type_texts: TypeTexts,
    pub(super) holds_infer_forms: bool,
    pub(super) macros: MacroFacts,
    pub(super) unnameable_types: Diagnostics,
    pub(super) structural_uses: StructuralUses,
    pub(super) reported_path_clashes: FxHashSet<StructuralUse>,
    pub(super) template_borrows: TemplateBorrows,
    pub(super) template_clauses: TemplateClauses,
    pub(super) changed_structs: FxHashSet<BindingId>,
}

impl TypingRecords {
    pub(super) fn new(template_borrows: TemplateBorrows) -> Self {
        Self {
            closure_types: Vec::new(),
            type_texts: TypeTexts::default(),
            holds_infer_forms: false,
            macros: MacroFacts::default(),
            unnameable_types: Diagnostics::default(),
            structural_uses: StructuralUses::default(),
            reported_path_clashes: FxHashSet::default(),
            template_borrows,
            template_clauses: TemplateClauses::default(),
            changed_structs: FxHashSet::default(),
        }
    }
}
