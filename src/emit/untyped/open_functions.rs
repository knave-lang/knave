use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::{BindingId, NumberTrait};
use crate::emit::plan::EmitPlan;
use crate::emit::runtime_supertraits::RuntimeSupertraits;
use crate::types::{
    GenericId, GenericParam, Scheme, SchemeBindings, TraitTable, Type, TypedArgument, TypedExpr,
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

    pub(in crate::emit) fn get(&self, function: BindingId) -> Option<&Rc<OpenFunction>> {
        self.functions.get(&function)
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
        (!in_result_only.is_empty() || !in_larger_arguments.is_empty()).then(|| Self {
            scheme: scheme.clone(),
            in_result_only,
            in_larger_arguments,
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

    pub(in crate::emit) fn open_beside_a_stated_result(
        &self,
        arguments: &[TypedArgument],
        is_untyped: impl Fn(&TypedExpr) -> bool,
    ) -> FxHashSet<GenericId> {
        let mut open = self.left_open_by(arguments, is_untyped);
        open.retain(|id| !self.result_mentions(*id));
        open
    }

    pub(in crate::emit) fn open_beside_an_open_result(
        &self,
        arguments: &[TypedArgument],
        is_untyped: impl Fn(&TypedExpr) -> bool,
    ) -> FxHashSet<GenericId> {
        let mut open = self.left_open_by(arguments, is_untyped);
        open.extend(&self.in_result_only);
        open
    }

    fn left_open_by(
        &self,
        arguments: &[TypedArgument],
        is_untyped: impl Fn(&TypedExpr) -> bool,
    ) -> FxHashSet<GenericId> {
        if arguments.is_empty() {
            return FxHashSet::default();
        }
        let parameters = self.scheme.body.parameters().unwrap_or_default();
        (self.in_larger_arguments.iter().copied())
            .filter(|id| {
                (parameters.iter().zip(arguments))
                    .filter(|(parameter, _)| parameter.mentions(*id))
                    .all(|(_, argument)| is_untyped(&argument.value))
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

    pub(in crate::emit) fn hold_a_function(&self, instantiated: &Type) -> bool {
        let bindings = SchemeBindings::new(&self.scheme).by_generic(instantiated);
        (self.in_result_only.iter())
            .any(|parameter| bindings.get(parameter).is_some_and(Type::holds_function))
    }

    pub(in crate::emit) fn are_the_whole_result(&self) -> bool {
        matches!(&self.scheme.body, Type::Function(_, _, result) if matches!(**result, Type::Generic(_)))
    }
}
