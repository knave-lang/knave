use crate::core::BindingId;
use crate::ownership::captured_reads::CapturedRead;
use crate::ownership::part_types::PartTypes;
use crate::types::{CopyRules, Type, TypeDeclarations};

pub struct CapturedPlace<'l> {
    local: BindingId,
    root_type: &'l Type,
    known_steps: Vec<Type>,
    is_followed: bool,
}

impl<'l> CapturedPlace<'l> {
    pub fn of(captured: &CapturedRead<'l>, types: &TypeDeclarations) -> Self {
        let known_steps = Self::known_steps(captured, types);
        Self {
            local: captured.place.root,
            root_type: captured.place.root_type,
            is_followed: known_steps.len() > captured.place.path.len(),
            known_steps,
        }
    }

    pub fn local(&self) -> BindingId {
        self.local
    }

    pub fn root_type(&self) -> &'l Type {
        self.root_type
    }

    pub fn is_owned(&self) -> bool {
        self.borrows().is_empty()
    }

    pub fn is_copy(&self, copy: &CopyRules) -> bool {
        self.known_steps.last().is_some_and(|ty| copy.is_copy(ty))
    }

    pub fn moves_as_it_is_borrowed(&self) -> bool {
        self.is_followed && matches!(self.borrows()[..], [] | [Type::Ref(..)])
    }

    pub fn moves_as_a_copy(&self, copy: &CopyRules) -> bool {
        self.moves_as_it_is_borrowed() && (!self.is_owned() || self.is_copy(copy))
    }

    fn borrows(&self) -> Vec<&Type> {
        let steps = self.known_steps.iter();
        steps.filter(|step| step.is_reference()).collect()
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
