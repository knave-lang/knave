use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::plan::EmitPlan;
use super::type_arguments::TypeArguments;
use super::types::RustTypes;
use crate::core::BindingId;
use crate::types::{GenericId, TraitTable, Type, TypedDefinition, TypedExprKind, TypedProgram};

#[derive(Default)]
pub(super) struct ResultOnlyFunctions {
    functions: FxHashMap<BindingId, ResultOnlyParameters>,
}

pub(super) struct ResultOnlyParameters {
    names: Vec<Option<Rc<str>>>,
    parameters: Vec<GenericId>,
    result: Type,
}

impl ResultOnlyFunctions {
    pub(super) fn of(program: &TypedProgram, plan: &EmitPlan) -> Self {
        let functions = plan
            .reached()
            .iter()
            .filter_map(|binding| {
                Some((*binding, ResultOnlyParameters::of(program, plan, *binding)?))
            })
            .collect();
        Self { functions }
    }

    pub(super) fn get(&self, function: BindingId) -> Option<&ResultOnlyParameters> {
        self.functions.get(&function)
    }

    pub(super) fn is_empty(&self) -> bool {
        self.functions.is_empty()
    }
}

impl ResultOnlyParameters {
    pub(super) fn of(program: &TypedProgram, plan: &EmitPlan, function: BindingId) -> Option<Self> {
        let definition = plan.definition(function)?;
        if definition.scheme.params.is_empty() {
            return None;
        }
        let (TypedExprKind::Fn(_), Type::Function(_, arguments, result)) =
            (&definition.value.kind, &definition.scheme.body)
        else {
            return None;
        };
        let fixed =
            Self::fixed_by_arguments(definition, arguments, program.declarations.traits().table());
        let parameters: Vec<GenericId> = (definition.scheme.params.iter())
            .map(|param| param.id)
            .filter(|id| result.mentions(*id) && !fixed.contains(id))
            .collect();
        (!parameters.is_empty()).then(|| Self {
            names: (definition.scheme.params.iter())
                .map(|param| (parameters.contains(&param.id)).then(|| Rc::clone(&param.name)))
                .collect(),
            parameters,
            result: result.as_ref().clone(),
        })
    }

    fn fixed_by_arguments(
        definition: &TypedDefinition,
        arguments: &[Type],
        traits: &TraitTable,
    ) -> FxHashSet<GenericId> {
        let params = &definition.scheme.params;
        let mut fixed: FxHashSet<GenericId> = (params.iter().map(|param| param.id))
            .filter(|id| arguments.iter().any(|argument| argument.mentions(*id)))
            .collect();
        for _ in params {
            let projected: Vec<&Type> = (params.iter())
                .filter(|param| fixed.contains(&param.id))
                .flat_map(|param| &param.bounds)
                .filter(|bound| {
                    (traits.get(bound.binding))
                        .is_some_and(|bound| bound.associated.is_some() || bound.reads_field)
                })
                .filter_map(|bound| bound.argument.as_ref())
                .collect();
            fixed.extend(
                (params.iter().map(|param| param.id))
                    .filter(|id| projected.iter().any(|argument| argument.mentions(*id))),
            );
        }
        fixed
    }

    pub(super) fn written(&self, types: &TypeArguments) -> Option<String> {
        let arguments: Vec<String> = (self.names.iter())
            .map(|name| {
                (name.as_ref().and_then(|name| types.rust_type(name)))
                    .map_or_else(|| RustTypes::INFERRED.to_string(), |rust| rust.text())
            })
            .collect();
        let settles = (arguments.iter()).any(|argument| argument != RustTypes::INFERRED);
        settles.then(|| arguments.join(", "))
    }

    pub(super) fn are_the_whole_result(&self) -> bool {
        matches!(self.result, Type::Generic(_))
    }

    pub(super) fn reach_past_the_first_argument(&self) -> bool {
        let Type::Named(_, arguments) = &self.result else {
            return false;
        };
        let mut later = arguments.iter().skip(1);
        later
            .any(|argument| (self.parameters.iter()).any(|parameter| argument.mentions(*parameter)))
    }
}
