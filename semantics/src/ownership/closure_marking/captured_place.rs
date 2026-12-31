use rustc_hash::FxHashSet;

use super::local_uses::LocalUses;
use super::owned_copies::OwnedCopies;
use crate::core::BindingId;
use crate::ownership::captured_reads::CapturedRead;
use crate::ownership::part_types::PartTypes;
use crate::types::{Type, TypeDeclarations};

pub struct CapturedPlace<'l> {
    local: BindingId,
    root_type: &'l Type,
    known_steps: Vec<Type>,
    is_followed: bool,
    is_a_parameter: bool,
    reaches_a_deftype: bool,
}

impl<'l> CapturedPlace<'l> {
    pub fn of(captured: &CapturedRead<'l>, uses: &LocalUses, types: &TypeDeclarations) -> Self {
        let known_steps = Self::known_steps(captured, types);
        Self {
            local: captured.place.root,
            root_type: captured.place.root_type,
            is_followed: known_steps.len() > captured.place.path.len(),
            is_a_parameter: uses.has_parameter(captured.place.root),
            reaches_a_deftype: (known_steps.iter()).any(|step| Self::is_a_deftype(step, types)),
            known_steps,
        }
    }

    pub fn local(&self) -> BindingId {
        self.local
    }

    pub fn root_type(&self) -> &'l Type {
        self.root_type
    }

    pub fn is_known_to_move_as_it_is_borrowed(&self) -> bool {
        self.moves_as_it_is_borrowed() && !self.reaches_a_deftype
    }

    pub fn moves_as_a_copy(&self, copies: &OwnedCopies) -> bool {
        self.moves_as_it_is_borrowed() && (!self.is_owned() || self.is_copied_by(copies))
    }

    pub fn is_in_a_value_with_a_destructor(&self, destroyed: &FxHashSet<BindingId>) -> bool {
        (self.known_steps.iter()).any(
            |step| matches!(step.referent(), Type::Named(owner, _) if destroyed.contains(owner)),
        )
    }

    fn moves_as_it_is_borrowed(&self) -> bool {
        self.is_followed
            && (self.is_owned() || self.is_lent_by_the_caller() || self.is_a_text_view())
    }

    fn is_a_text_view(&self) -> bool {
        matches!(self.known_steps.as_slice(), [whole] if whole.without_written_lifetimes() == Type::str_ref())
    }

    fn is_owned(&self) -> bool {
        self.borrows() == 0
    }

    fn is_lent_by_the_caller(&self) -> bool {
        self.is_a_parameter && self.is_behind_one_shared_borrow()
    }

    fn is_behind_one_shared_borrow(&self) -> bool {
        let mut steps = self.known_steps.iter();
        self.borrows() == 1 && steps.any(|step| matches!(step, Type::Ref(..)))
    }

    fn borrows(&self) -> usize {
        let steps = self.known_steps.iter();
        steps.map(Type::depth_of_references_and_muts).sum()
    }

    fn is_copied_by(&self, copies: &OwnedCopies) -> bool {
        (self.known_steps.last()).is_some_and(|ty| copies.may_move(ty))
    }

    fn is_a_deftype(step: &Type, types: &TypeDeclarations) -> bool {
        matches!(step.referent(), Type::Named(binding, _)
            if types.rust_types().get(*binding).is_some() && types.enums().get(*binding).is_none())
    }

    fn known_steps(captured: &CapturedRead, types: &TypeDeclarations) -> Vec<Type> {
        let parts = PartTypes::new(types);
        let mut labels = captured.place.path.iter();
        std::iter::successors(Some(captured.place.root_type.clone()), |step| {
            parts.at(step.referent(), labels.next()?)
        })
        .collect()
    }
}
