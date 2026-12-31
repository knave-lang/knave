use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::function_types::FunctionTypes;
use super::plan::EmitPlan;
use super::type_arguments::TypeArguments;
use super::types::RustTypes;
use crate::core::BindingId;
use crate::types::{
    GenericId, GenericParam, Scheme, SchemeBindings, TraitTable, Type, TypedExprKind, TypedProgram,
};

#[derive(Default)]
pub(super) struct ResultOnlyFunctions {
    functions: FxHashMap<BindingId, Rc<ResultOnlyParameters>>,
}

pub(super) struct ResultOnlyParameters {
    scheme: Scheme,
    parameters: FxHashSet<GenericId>,
}

impl ResultOnlyFunctions {
    pub(super) fn of(program: &TypedProgram, plan: &EmitPlan) -> Self {
        let functions = plan
            .reached()
            .iter()
            .filter_map(|binding| {
                let parameters = ResultOnlyParameters::of(program, plan, *binding)?;
                Some((*binding, Rc::new(parameters)))
            })
            .collect();
        Self { functions }
    }

    pub(super) fn get(&self, function: BindingId) -> Option<&Rc<ResultOnlyParameters>> {
        self.functions.get(&function)
    }

    pub(super) fn is_empty(&self) -> bool {
        self.functions.is_empty()
    }
}

impl ResultOnlyParameters {
    fn of(program: &TypedProgram, plan: &EmitPlan, function: BindingId) -> Option<Self> {
        let definition = plan.definitions().definition(function)?;
        let scheme = &definition.scheme;
        if scheme.params.is_empty() {
            return None;
        }
        let (TypedExprKind::Fn(_), Type::Function(_, arguments, result)) =
            (&definition.value.kind, &scheme.body)
        else {
            return None;
        };
        let traits = program.declarations.traits().table();
        let fixed = Self::fixed_by(arguments, &scheme.params, traits);
        let parameters: FxHashSet<GenericId> = (scheme.params.iter())
            .map(|param| param.id)
            .filter(|id| result.mentions(*id) && !fixed.contains(id))
            .collect();
        (!parameters.is_empty()).then_some(Self {
            scheme: scheme.clone(),
            parameters,
        })
    }

    fn fixed_by(
        arguments: &[Type],
        params: &[GenericParam],
        traits: &TraitTable,
    ) -> FxHashSet<GenericId> {
        let mut fixed = Self::mentioned_in(&arguments.iter().collect::<Vec<_>>(), params);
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
            fixed.extend(Self::mentioned_in(&projected, params));
        }
        fixed
    }

    fn mentioned_in(types: &[&Type], params: &[GenericParam]) -> FxHashSet<GenericId> {
        (params.iter().map(|param| param.id))
            .filter(|id| types.iter().any(|ty| ty.mentions(*id)))
            .collect()
    }

    pub(super) fn written(
        &self,
        types: &TypeArguments,
        function_types: FunctionTypes,
    ) -> Option<String> {
        let arguments: Vec<String> = (self.scheme.params.iter())
            .map(|param| {
                (self.parameters.contains(&param.id))
                    .then(|| types.nameable_type(&param.name, function_types))
                    .flatten()
                    .map_or_else(|| RustTypes::INFERRED.to_string(), |rust| rust.text())
            })
            .collect();
        let settles = (arguments.iter()).any(|argument| argument != RustTypes::INFERRED);
        settles.then(|| arguments.join(", "))
    }

    pub(super) fn hold_a_function(&self, instantiated: &Type) -> bool {
        let bindings = SchemeBindings::new(&self.scheme).by_generic(instantiated);
        (self.parameters.iter())
            .any(|parameter| bindings.get(parameter).is_some_and(Type::holds_function))
    }

    pub(super) fn are_the_whole_result(&self) -> bool {
        matches!(&self.scheme.body, Type::Function(_, _, result) if matches!(**result, Type::Generic(_)))
    }
}
