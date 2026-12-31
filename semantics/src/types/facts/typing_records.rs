use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::diagnostic::Diagnostics;
use crate::types::facts::MacroFacts;
use crate::types::rounds::CheckWork;
use crate::types::templates::{TemplateBorrows, TemplateClauses, TemplateRecords};
use crate::types::traits::StructuralUses;
use crate::types::typed::{ClosureType, Coercions, TypeTexts};

pub(in crate::types) struct TypingRecords {
    pub(in crate::types) closure_types: Vec<ClosureType>,
    pub(in crate::types) type_texts: TypeTexts,
    pub(in crate::types) holds_infer_forms: bool,
    pub(in crate::types) macros: MacroFacts,
    pub(in crate::types) coercions: Coercions,
    pub(in crate::types) unnameable_types: Diagnostics,
    pub(in crate::types) structural_uses: StructuralUses,
    pub(in crate::types) templates: TemplateRecords,
    pub(in crate::types) changed_structs: FxHashSet<BindingId>,
    pub(in crate::types) checking: CheckWork,
}

impl TypingRecords {
    pub(in crate::types) fn new(template_borrows: TemplateBorrows) -> Self {
        Self {
            closure_types: Vec::new(),
            type_texts: TypeTexts::default(),
            holds_infer_forms: false,
            macros: MacroFacts::default(),
            coercions: Coercions::default(),
            unnameable_types: Diagnostics::default(),
            structural_uses: StructuralUses::default(),
            templates: TemplateRecords {
                borrows: template_borrows,
                clauses: TemplateClauses::default(),
            },
            changed_structs: FxHashSet::default(),
            checking: CheckWork::default(),
        }
    }
}
