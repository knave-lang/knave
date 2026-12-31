use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::untyped_values::UntypedValues;
use crate::core::{BindingId, NumberTrait};
use crate::emit::plan::EmitPlan;
use crate::emit::runtime_supertraits::RuntimeSupertraits;
use crate::types::stated_types::SoughtNumber;
use crate::types::{
    GenericId, GenericParam, Scheme, SchemeBindings, TraitTable, Type, TypedArgument,
    TypedExprKind, TypedProgram,
};

#[derive(Default)]
pub(in crate::emit) struct OpenFunctions {
    functions: FxHashMap<BindingId, Rc<OpenFunction>>,
}

pub(in crate::emit) struct OpenFunction {
    scheme: Scheme,
    in_result_only: FxHashSet<GenericId>,
    in_larger_arguments: FxHashSet<GenericId>,
    literal_parameters: FxHashSet<GenericId>,
}

impl OpenFunctions {
    pub(in crate::emit) fn of(program: &TypedProgram, plan: &EmitPlan) -> Self {
        let functions = plan
            .reached()
            .iter()
            .filter_map(|binding| {
                let function = OpenFunction::of(program, plan, *binding)?;
                Some((*binding, Rc::new(function)))
            })
            .collect();
        Self { functions }
    }

    pub(super) fn get(&self, function: BindingId) -> Option<&Rc<OpenFunction>> {
        self.functions.get(&function)
    }

    pub(super) fn any_has_literal_parameters(&self) -> bool {
        (self.functions.values()).any(|function| !function.literal_parameters.is_empty())
    }

    pub(in crate::emit) fn is_empty(&self) -> bool {
        self.functions.is_empty()
    }
}

impl OpenFunction {
    fn of(program: &TypedProgram, plan: &EmitPlan, function: BindingId) -> Option<Self> {
        let definition = plan.definition(function)?;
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
        let in_result_only: FxHashSet<GenericId> = (scheme.params.iter())
            .map(|param| param.id)
            .filter(|id| result.mentions(*id) && !fixed.contains(id))
            .collect();
        let in_larger_arguments = Self::numbers_in_larger_types(arguments, scheme, traits);
        let literal_parameters: FxHashSet<GenericId> = (scheme.params.iter())
            .map(|param| param.id)
            .filter(|id| program.generic_origins.is_from_a_disputed_literal(*id))
            .collect();
        let sets = [&in_result_only, &in_larger_arguments, &literal_parameters];
        sets.iter().any(|set| !set.is_empty()).then(|| Self {
            scheme: scheme.clone(),
            in_result_only,
            in_larger_arguments,
            literal_parameters,
        })
    }

    fn numbers_in_larger_types(
        arguments: &[Type],
        scheme: &Scheme,
        traits: &TraitTable,
    ) -> FxHashSet<GenericId> {
        (scheme.params.iter())
            .filter(|param| Self::is_number(param, traits))
            .map(|param| param.id)
            .filter(|id| {
                (arguments.iter()).all(|argument| *argument != Type::Generic(*id))
                    && (arguments.iter()).any(|argument| argument.mentions(*id))
            })
            .collect()
    }

    fn is_number(param: &GenericParam, traits: &TraitTable) -> bool {
        let paths: Vec<String> = (param.bounds.iter())
            .filter_map(|bound| traits.get(bound.binding))
            .map(|bound| bound.path.to_string())
            .collect();
        RuntimeSupertraits::cover(NumberTrait::PATH, &paths)
    }

    pub(super) fn open_beside_a_stated_result(
        &self,
        arguments: &[TypedArgument],
        untyped: &UntypedValues<'_>,
    ) -> FxHashSet<GenericId> {
        let mut open = self.left_open_by(arguments, untyped);
        open.retain(|id| !self.result_mentions(*id));
        open
    }

    pub(super) fn open_beside_an_open_result(
        &self,
        arguments: &[TypedArgument],
        untyped: &UntypedValues<'_>,
    ) -> FxHashSet<GenericId> {
        let mut open = self.left_open_by(arguments, untyped);
        open.extend(&self.in_result_only);
        open
    }

    pub(super) fn in_result_only(&self) -> &FxHashSet<GenericId> {
        &self.in_result_only
    }

    pub(super) fn literal_parameters(&self) -> &FxHashSet<GenericId> {
        &self.literal_parameters
    }

    fn left_open_by(
        &self,
        arguments: &[TypedArgument],
        untyped: &UntypedValues<'_>,
    ) -> FxHashSet<GenericId> {
        let parameters = self.scheme.body.parameters().unwrap_or_default();
        (self.in_larger_arguments.iter().copied())
            .filter(|generic| {
                (parameters.iter().zip(arguments))
                    .map(|(parameter, argument)| (SoughtNumber::new(parameter, *generic), argument))
                    .filter(|(sought, _)| sought.is_in_the_parameter())
                    .all(|(sought, argument)| untyped.include(&argument.value, sought))
            })
            .collect()
    }

    fn result_mentions(&self, id: GenericId) -> bool {
        matches!(&self.scheme.body, Type::Function(_, _, result) if result.mentions(id))
    }

    pub(in crate::emit) fn scheme(&self) -> &Scheme {
        &self.scheme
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

    pub(super) fn result_only_arguments_hold_a_function(&self, instantiated: &Type) -> bool {
        let bindings = SchemeBindings::new(&self.scheme).by_generic(instantiated);
        (self.in_result_only.iter())
            .any(|parameter| bindings.get(parameter).is_some_and(Type::holds_function))
    }

    pub(super) fn returns_a_bare_type_parameter(&self) -> bool {
        matches!(&self.scheme.body, Type::Function(_, _, result) if matches!(**result, Type::Generic(_)))
    }
}
