use rustc_hash::FxHashMap;

use crate::core::RustClause;
use crate::diagnostic::Diagnostic;
use crate::types::changed_operand::{ChangedOperand, OperandChange};
use crate::types::copy::CopyRules;
use crate::types::declarations::Declarations;
use crate::types::display::TypeDisplay;
use crate::types::problems::ClauseProblems;
use crate::types::ty::{GenericId, GenericParam, Type};

pub(super) struct ClauseOperands<'c> {
    copies: CopyRules<'c>,
    display: TypeDisplay<'c>,
}

impl<'c> ClauseOperands<'c> {
    pub(super) fn new(
        declarations: &'c Declarations,
        generics: &'c FxHashMap<GenericId, GenericParam>,
        display: TypeDisplay<'c>,
    ) -> Self {
        Self {
            copies: CopyRules::new(declarations, generics),
            display,
        }
    }

    pub(super) fn uncopied(
        &self,
        written: &RustClause,
        passed: impl Fn(usize) -> Option<Type>,
    ) -> Vec<(usize, Diagnostic)> {
        Self::changed(written)
            .filter_map(|changed| {
                let passed = passed(changed.argument)?;
                (!self.copies.is_copy(&passed))
                    .then(|| (changed.argument, self.uncopied_problem(changed, &passed)))
            })
            .collect()
    }

    fn changed(written: &RustClause) -> impl Iterator<Item = ChangedOperand> + '_ {
        let passing = &written.passing;
        let made = passing
            .new_operands
            .arguments()
            .map(|argument| (argument, OperandChange::Made));
        let dropped = passing
            .dropped_operands
            .arguments()
            .map(|argument| (argument, OperandChange::Dropped));
        made.chain(dropped)
            .map(|(argument, change)| ChangedOperand {
                argument,
                change,
                clause: written.target.span(),
            })
    }

    fn uncopied_problem(&self, changed: ChangedOperand, passed: &Type) -> Diagnostic {
        let needed = self.display.needed(self.copies.copy_trait(), None, passed);
        ClauseProblems::uncopied_operand(changed, &self.display.show(passed), needed.name())
    }
}
