use super::application_form::ApplicationForm;
use super::part_places::PartPlaces;
use crate::types::{GenericId, Type, TypedExpr, TypedExprKind};

pub(in crate::emit) struct Application<'e> {
    pub(super) generics: Vec<GenericId>,
    pub(super) result: Type,
    pub(super) parts: Vec<ApplicationPart<'e>>,
    pub(super) form: ApplicationForm,
}

pub(in crate::emit) struct ApplicationPart<'e> {
    pub(in crate::emit) declared: Type,
    pub(in crate::emit) value: &'e TypedExpr,
}

impl<'e> Application<'e> {
    pub(in crate::emit) fn parts(&self) -> &[ApplicationPart<'e>] {
        &self.parts
    }

    pub(in crate::emit) fn parts_in_checking_order(
        &self,
    ) -> impl Iterator<Item = (usize, &ApplicationPart<'e>)> {
        let checks_closures_last =
            matches!(self.form, ApplicationForm::Call | ApplicationForm::Method);
        let is_last = move |(_, part): &(usize, &ApplicationPart<'e>)| {
            checks_closures_last && matches!(part.value.kind, TypedExprKind::Fn(_))
        };
        let positioned = self.parts.iter().enumerate();
        let earlier = positioned.clone().filter(move |part| !is_last(part));
        earlier.chain(positioned.filter(is_last))
    }

    pub(in crate::emit) fn form(&self) -> ApplicationForm {
        self.form
    }

    pub(in crate::emit) fn repeats_cast_at(&self, place: &[usize]) -> bool {
        let is_within_a_holder = place.len() > 1;
        self.form == ApplicationForm::Call && is_within_a_holder
    }

    pub(in crate::emit) fn passes_result_type_to(&self, position: usize) -> bool {
        let is_receiver = self.form == ApplicationForm::Method && position == 0;
        let is_closure = matches!(self.parts[position].declared, Type::Function(..));
        self.form != ApplicationForm::Block && !is_receiver && !is_closure
    }

    pub(in crate::emit) fn part_places(&self, part: &ApplicationPart<'_>) -> PartPlaces {
        PartPlaces::between(&self.generics, &part.declared, &part.value.ty)
    }

    pub(in crate::emit) fn result_places(&self, built: &Type) -> PartPlaces {
        PartPlaces::between(&self.generics, &self.result, built)
    }
}
