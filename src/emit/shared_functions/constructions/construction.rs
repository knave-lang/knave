use super::construction_form::ConstructionForm;
use super::part_places::PartPlaces;
use crate::types::{GenericId, Type, TypedExpr, TypedExprKind};

pub(in crate::emit) struct Construction<'e> {
    pub(super) generics: Vec<GenericId>,
    pub(super) result: Type,
    pub(super) parts: Vec<ConstructionPart<'e>>,
    pub(super) form: ConstructionForm,
}

pub(in crate::emit) struct ConstructionPart<'e> {
    pub(in crate::emit) declared: Type,
    pub(in crate::emit) value: &'e TypedExpr,
}

impl<'e> Construction<'e> {
    pub(in crate::emit) fn parts_in_checking_order(
        &self,
    ) -> impl Iterator<Item = &ConstructionPart<'e>> {
        let is_last = |part: &&ConstructionPart<'e>| {
            self.form == ConstructionForm::Arguments
                && matches!(part.value.kind, TypedExprKind::Fn(_))
        };
        let earlier = self.parts.iter().filter(move |part| !is_last(part));
        earlier.chain(self.parts.iter().filter(is_last))
    }

    pub(in crate::emit) fn form(&self) -> ConstructionForm {
        self.form
    }

    pub(in crate::emit) fn part_places(&self, part: &ConstructionPart<'_>) -> PartPlaces {
        PartPlaces::between(&self.generics, &part.declared, &part.value.ty)
    }

    pub(in crate::emit) fn result_places(&self, built: &Type) -> PartPlaces {
        PartPlaces::between(&self.generics, &self.result, built)
    }
}
