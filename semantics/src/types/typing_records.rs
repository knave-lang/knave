use rustc_hash::FxHashSet;

use super::coercions::Coercions;
use super::macros::MacroFacts;
use super::runs::CheckWork;
use super::structural_uses::StructuralUses;
use super::template_clauses::TemplateClauses;
use super::templates::{TemplateBorrows, TemplateRecords};
use super::type_text::TypeTexts;
use super::typed::ClosureType;
use crate::core::{BindingId, TemplateStops};
use crate::diagnostic::Diagnostics;

pub(super) struct TypingRecords {
    pub(super) closure_types: Vec<ClosureType>,
    pub(super) type_texts: TypeTexts,
    pub(super) holds_infer_forms: bool,
    pub(super) macros: MacroFacts,
    pub(super) coercions: Coercions,
    pub(super) unnameable_types: Diagnostics,
    pub(super) structural_uses: StructuralUses,
    pub(super) templates: TemplateRecords,
    pub(super) changed_structs: FxHashSet<BindingId>,
    pub(super) checking: CheckWork,
}

impl TypingRecords {
    pub(super) fn new(template_borrows: TemplateBorrows) -> Self {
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
                stops: TemplateStops::default(),
            },
            changed_structs: FxHashSet::default(),
            checking: CheckWork::default(),
        }
    }
}
