use rustc_hash::FxHashSet;

use crate::types::fields::FieldReader;
use crate::types::generalization::MentionedGenerics;
use crate::types::ty::{GenericId, Type};

#[derive(Clone)]
pub(super) struct ReadGenerics {
    ids: FxHashSet<GenericId>,
}

impl ReadGenerics {
    pub(super) fn of(readers: &[FieldReader]) -> Self {
        (readers.iter())
            .flat_map(|reader| MentionedGenerics::of(&reader.read).into_ids())
            .collect()
    }

    pub(super) fn remove_reads_of(&mut self, readers: &[&FieldReader]) -> bool {
        let known = self.ids.len();
        for reader in readers {
            for generic in MentionedGenerics::of(&reader.read).into_ids() {
                self.ids.remove(&generic);
            }
        }
        self.ids.len() < known
    }

    pub(super) fn contain(&self, generic: GenericId) -> bool {
        self.ids.contains(&generic)
    }

    pub(super) fn fill_a_struct_passed_to(&self, function: &Type) -> bool {
        match function {
            Type::Function(_, parameters, _) => {
                parameters.iter().any(|passed| self.fill_a_part_of(passed))
            }
            _ => false,
        }
    }

    fn fill_a_part_of(&self, passed: &Type) -> bool {
        let is_read =
            |part: &&Type| matches!(part, Type::Generic(generic) if self.contain(*generic));
        let parts = passed.parts();
        let is_filled = matches!(passed, Type::Named(..)) && parts.iter().any(is_read);
        is_filled || parts.into_iter().any(|part| self.fill_a_part_of(part))
    }

    pub(super) fn leave_open(&self, argument: &Type) -> bool {
        let mut mentioned = MentionedGenerics::of(argument).into_ids().into_iter();
        argument.has_vars() || mentioned.any(|generic| self.contain(generic))
    }
}

impl FromIterator<GenericId> for ReadGenerics {
    fn from_iter<I: IntoIterator<Item = GenericId>>(ids: I) -> Self {
        Self {
            ids: ids.into_iter().collect(),
        }
    }
}
