mod function_labels;
mod result_lambdas;

use rustc_hash::FxHashSet;

use function_labels::FunctionLabels;
use result_lambdas::ResultLambdas;

use super::checked_program::CheckedProgram;
use crate::core::{BindingId, Item, ItemKind, TraitMethod, TypeExpr};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::declarations::TypeDeclarations;
use crate::types::passing::MethodReceivers;
use crate::types::problems::TypeProblems;
use crate::types::ty::{Type, TypeDisplay};
use crate::types::typed::{TypedDefinition, TypedExpr, TypedExprKind, TypedLambda};

pub(in crate::types) struct UnnameableType {
    opaque: Type,
    span: Span,
    place: UnnameablePlace,
}

#[derive(Clone, Copy)]
enum UnnameablePlace {
    FunctionType,
    StoredValue,
    ClosureReceiver,
}

pub(in crate::types) struct OpaquePositions<'c> {
    types: &'c TypeDeclarations,
    receivers: MethodReceivers<'c>,
    checked: CheckedProgram<'c>,
}

impl UnnameableType {
    pub(in crate::types) fn diagnostic(&self, display: &TypeDisplay) -> Diagnostic {
        let shown = &display.show(&self.opaque);
        match self.place {
            UnnameablePlace::FunctionType => TypeProblems::unnameable_type(shown, self.span),
            UnnameablePlace::StoredValue => TypeProblems::stored_unnameable_type(shown, self.span),
            UnnameablePlace::ClosureReceiver => {
                TypeProblems::closure_receiver_unnameable_type(shown, self.span)
            }
        }
    }
}

impl<'c> OpaquePositions<'c> {
    pub(in crate::types) fn new(
        types: &'c TypeDeclarations,
        receivers: MethodReceivers<'c>,
        checked: CheckedProgram<'c>,
    ) -> Self {
        Self {
            types,
            receivers,
            checked,
        }
    }

    pub(in crate::types) fn unnameable(&self) -> Vec<UnnameableType> {
        let mut reporting_forms: Vec<Span> = Vec::new();
        let mut found = Vec::new();
        let closure_owners = self.owners_of_closures_taking_opaque();
        for item in self.items() {
            if Self::reported_by_its_form(&reporting_forms, item.span) {
                continue;
            }
            let unnameable = self.in_item(&item.kind, &closure_owners);
            if !unnameable.is_empty() {
                reporting_forms.push(item.span);
            }
            found.extend(unnameable);
        }
        Self::once_per_span(found)
    }

    fn items(&self) -> impl Iterator<Item = &Item> {
        self.checked.modules.iter().flat_map(|module| &module.items)
    }

    fn owners_of_closures_taking_opaque(&self) -> Vec<BindingId> {
        self.checked
            .closures
            .iter()
            .filter(|closure| self.takes_opaque(&closure.ty))
            .map(|closure| closure.definition)
            .collect()
    }

    fn takes_opaque(&self, closure: &Type) -> bool {
        closure
            .parameters()
            .into_iter()
            .flatten()
            .any(|parameter| self.opaque_part(parameter).is_some())
    }

    fn reported_by_its_form(reporting_forms: &[Span], item: Span) -> bool {
        reporting_forms.iter().any(|form| form.contains(item))
    }

    fn once_per_span(found: Vec<UnnameableType>) -> Vec<UnnameableType> {
        let mut reported = FxHashSet::default();
        found
            .into_iter()
            .filter(|unnameable| reported.insert(unnameable.span))
            .collect()
    }

    fn in_item(&self, item: &ItemKind, closure_owners: &[BindingId]) -> Vec<UnnameableType> {
        match item {
            ItemKind::Def(binding, _) => self.in_definition(*binding, closure_owners),
            ItemKind::Struct(binding, ..) => self.in_struct(*binding),
            ItemKind::Enum(binding, ..) => self.in_enum(*binding),
            ItemKind::Trait(.., methods) => self.in_trait(methods),
            ItemKind::Signature(..)
            | ItemKind::Derive(..)
            | ItemKind::RustTrait(..)
            | ItemKind::Impl(..)
            | ItemKind::RustType(..)
            | ItemKind::MismatchHelp(..)
            | ItemKind::TextView(..) => Vec::new(),
        }
    }

    fn in_definition(
        &self,
        binding: BindingId,
        closure_owners: &[BindingId],
    ) -> Vec<UnnameableType> {
        self.checked
            .definitions
            .get(&binding)
            .map_or_else(Vec::new, |definition| {
                let in_signature = self.in_function(binding, definition);
                let in_closures = if closure_owners.contains(&binding) {
                    self.in_local_closures(&definition.value)
                } else {
                    Vec::new()
                };
                in_signature.into_iter().chain(in_closures).collect()
            })
    }

    fn in_local_closures(&self, value: &TypedExpr) -> Vec<UnnameableType> {
        value
            .let_bindings()
            .flat_map(|(_, bound)| ResultLambdas::new(bound).all())
            .flat_map(|lambda| self.in_closure(lambda))
            .collect()
    }

    fn in_closure(&self, lambda: &TypedLambda) -> Vec<UnnameableType> {
        lambda
            .params
            .iter()
            .filter_map(|param| Some((param, self.opaque_part(&param.ty)?)))
            .filter(|(param, _)| self.receivers.calls_method_on(&lambda.body, param.binding))
            .map(|(param, opaque)| UnnameableType {
                opaque: opaque.clone(),
                span: param.span,
                place: UnnameablePlace::ClosureReceiver,
            })
            .collect()
    }

    fn in_function(&self, binding: BindingId, definition: &TypedDefinition) -> Vec<UnnameableType> {
        let TypedExprKind::Fn(lambda) = &definition.value.kind else {
            return Vec::new();
        };
        self.in_signature(&definition.value.ty, || self.labels(binding, lambda))
    }

    fn in_trait(&self, methods: &[TraitMethod]) -> Vec<UnnameableType> {
        methods
            .iter()
            .flat_map(|method| self.in_trait_method(method))
            .collect()
    }

    fn in_trait_method(&self, method: &TraitMethod) -> Vec<UnnameableType> {
        self.checked
            .definitions
            .get(&method.binding)
            .zip(FunctionLabels::written(&method.signature))
            .map_or_else(Vec::new, |(declaration, labels)| {
                self.in_signature(&declaration.value.ty, || labels)
            })
    }

    fn in_signature<'f>(
        &self,
        ty: &Type,
        labels: impl Fn() -> FunctionLabels<'f>,
    ) -> Vec<UnnameableType> {
        let Type::Function(_, parameters, result) = ty else {
            return Vec::new();
        };
        let in_parameters = parameters
            .iter()
            .enumerate()
            .filter_map(|(position, parameter)| {
                self.unnameable_at(parameter, || labels().parameter(position))
            });
        let in_result = self.unnameable_at(result, || labels().result());
        in_parameters.chain(in_result).collect()
    }

    fn in_struct(&self, binding: BindingId) -> Vec<UnnameableType> {
        self.types
            .structs
            .get(binding)
            .into_iter()
            .flat_map(|definition| definition.fields.iter().zip(&definition.field_spans))
            .filter_map(|((_, ty), span)| self.stored_at(ty, *span))
            .collect()
    }

    fn in_enum(&self, binding: BindingId) -> Vec<UnnameableType> {
        self.types
            .enums
            .get(binding)
            .into_iter()
            .flat_map(|definition| &definition.variants)
            .flat_map(|variant| {
                variant
                    .payload_types()
                    .into_iter()
                    .zip(&variant.payload_spans)
            })
            .filter_map(|(ty, span)| self.stored_at(ty, *span))
            .collect()
    }

    fn stored_at(&self, ty: &Type, span: Span) -> Option<UnnameableType> {
        self.unnameable_at(ty, || Some(span))
            .or_else(|| self.stored_opaque_at(ty, span))
    }

    fn stored_opaque_at(&self, ty: &Type, span: Span) -> Option<UnnameableType> {
        Some(UnnameableType {
            opaque: self.opaque_part(ty)?.clone(),
            span,
            place: UnnameablePlace::StoredValue,
        })
    }

    fn unnameable_at(
        &self,
        ty: &Type,
        label: impl FnOnce() -> Option<Span>,
    ) -> Option<UnnameableType> {
        let opaque = self.opaque_in_function(ty)?;
        Some(UnnameableType {
            opaque: opaque.clone(),
            span: label()?,
            place: UnnameablePlace::FunctionType,
        })
    }

    fn labels<'f>(&'f self, binding: BindingId, lambda: &'f TypedLambda) -> FunctionLabels<'f> {
        self.signature(binding)
            .and_then(FunctionLabels::written)
            .unwrap_or(FunctionLabels::Inferred(lambda))
    }

    fn signature(&self, binding: BindingId) -> Option<&TypeExpr> {
        self.items().find_map(|item| match &item.kind {
            ItemKind::Signature(signed, signature) if *signed == binding => Some(signature),
            _ => None,
        })
    }

    fn opaque_in_function<'t>(&self, ty: &'t Type) -> Option<&'t Type> {
        match ty {
            Type::Function(..) => ty
                .parts()
                .into_iter()
                .find_map(|part| self.opaque_part(part)),
            _ => ty
                .parts()
                .into_iter()
                .find_map(|part| self.opaque_in_function(part)),
        }
    }

    fn opaque_part<'t>(&self, ty: &'t Type) -> Option<&'t Type> {
        match ty {
            Type::Named(binding, _) if self.types.rust_types.is_opaque(*binding) => Some(ty),
            _ => ty
                .parts()
                .into_iter()
                .find_map(|part| self.opaque_part(part)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::OpaquePositions;
    use crate::source::{SourceId, Span};

    #[test]
    fn only_an_item_inside_an_earlier_reporting_form_is_skipped() {
        let source = SourceId::new(0);
        let reporting_form = Span::new(source, 10..50);
        let inside = Span::new(source, 20..30);
        let enclosing = Span::new(source, 0..60);
        assert!(OpaquePositions::reported_by_its_form(
            &[reporting_form],
            inside
        ));
        assert!(!OpaquePositions::reported_by_its_form(
            &[reporting_form],
            enclosing
        ));
    }
}
