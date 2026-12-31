use super::carried_type::CarriedType;
use super::carrying_argument::CarryingArgument;
use super::own_types::OwnTypes;
use super::type_carrier::TypeCarrier;
use crate::core::BindingId;
use crate::types::function_uses::use_kind::UseKind;
use crate::types::function_uses::use_site::UseSite;
use crate::types::function_uses::use_types::UseTypes;
use crate::types::instantiation_target::InstantiationTarget;
use crate::types::stated_types::SoughtNumber;
use crate::types::ty::{GenericId, Type};
use crate::types::typed::TypedArgument;

pub(in crate::types) struct CollectedUse<'t> {
    site: UseSite,
    arguments: &'t [TypedArgument],
}

impl<'t> CollectedUse<'t> {
    pub(in crate::types) fn new(site: UseSite, arguments: &'t [TypedArgument]) -> Self {
        Self { site, arguments }
    }

    pub(in crate::types) fn enclosing(&self) -> BindingId {
        self.site.enclosing
    }

    pub(in crate::types) fn into_site(self) -> UseSite {
        self.site
    }

    pub(super) fn types_given_to(&self, target: &InstantiationTarget) -> UseTypes {
        target.types_given(&self.site.actual)
    }

    pub(super) fn argument_for(
        &self,
        literal: GenericId,
        target: &InstantiationTarget,
        own_types: &OwnTypes<'_>,
    ) -> Option<CarryingArgument> {
        let parameters = target.body().parameters().unwrap_or_default();
        (parameters.iter().zip(self.arguments))
            .map(|(parameter, argument)| (SoughtNumber::new(parameter, literal), &argument.value))
            .filter(|(sought, _)| sought.is_in_the_parameter())
            .find(|(sought, value)| own_types.include(value, *sought))
            .map(|(_, value)| CarryingArgument::new(value))
    }

    pub(super) fn carried(
        &self,
        literal: GenericId,
        target: &InstantiationTarget,
    ) -> Option<CarriedType> {
        match self.site.kind {
            UseKind::Call => self.result_carried_by(TypeCarrier::CallResult),
            UseKind::Value => (self.parameter_carrying(literal, target))
                .or_else(|| self.result_carried_by(TypeCarrier::ValueResult)),
        }
    }

    fn parameter_carrying(
        &self,
        literal: GenericId,
        target: &InstantiationTarget,
    ) -> Option<CarriedType> {
        let (declared, given) = (target.body().parameters()?, self.site.actual.parameters()?);
        let (_, whole) =
            (declared.iter().zip(given)).find(|(parameter, _)| parameter.mentions(literal))?;
        Some(self.carried_by(TypeCarrier::ValueParameter, whole))
    }

    fn result_carried_by(&self, carrier: TypeCarrier) -> Option<CarriedType> {
        match &self.site.actual {
            Type::Function(_, _, result) => Some(self.carried_by(carrier, result)),
            _ => None,
        }
    }

    fn carried_by(&self, carrier: TypeCarrier, whole: &Type) -> CarriedType {
        CarriedType {
            carrier,
            place: self.site.span,
            whole: whole.clone(),
        }
    }
}
