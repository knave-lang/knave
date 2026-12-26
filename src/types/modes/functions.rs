use std::rc::Rc;

use rustc_hash::FxHashMap;

use crate::core::BindingId;
pub use crate::types::ParamMode;
use crate::types::{
    CopyRules, ProgramDefinitions, Type, TypedBinder, TypedDefinition, TypedExpr, TypedExprKind,
    TypedLambda, TypedProgram,
};

pub struct ParamSlot {
    pub binding: BindingId,
    pub ty: Type,
    pub inferable: bool,
}

pub struct FunctionInfo {
    pub lambda: Rc<TypedLambda>,
    pub params: Vec<ParamSlot>,
}

#[derive(Default)]
pub struct FunctionTable {
    definitions: FxHashMap<BindingId, FunctionInfo>,
    local_closures: FxHashMap<BindingId, FunctionInfo>,
}

impl FunctionTable {
    pub fn collect(program: &TypedProgram) -> Self {
        let definitions: Vec<&TypedDefinition> = ProgramDefinitions::new(program).iter().collect();
        Self::of(&definitions)
    }

    pub(in crate::types) fn of(definitions: &[&TypedDefinition]) -> Self {
        let top_level = definitions.iter().filter_map(|definition| {
            Self::lambda(&definition.value).map(|lambda| (definition.binding, Self::info(lambda)))
        });
        let local_closures = definitions
            .iter()
            .flat_map(|definition| definition.value.let_bindings())
            .filter_map(|(binder, value)| {
                Self::lambda(value).map(|lambda| (binder.binding, Self::closure_info(lambda)))
            });
        Self {
            definitions: top_level.collect(),
            local_closures: local_closures.collect(),
        }
    }

    pub fn get(&self, binding: BindingId) -> Option<&FunctionInfo> {
        self.definitions
            .get(&binding)
            .or_else(|| self.local_closures.get(&binding))
    }

    pub fn iter(&self) -> impl Iterator<Item = (&BindingId, &FunctionInfo)> {
        self.definitions.iter().chain(&self.local_closures)
    }

    pub fn definitions(&self) -> impl Iterator<Item = &FunctionInfo> {
        self.definitions.values()
    }

    pub fn definition_bindings(&self) -> impl Iterator<Item = BindingId> + '_ {
        self.definitions.keys().copied()
    }

    pub fn definition(&self, binding: BindingId) -> Option<&FunctionInfo> {
        self.definitions.get(&binding)
    }

    pub fn fixed_mode(slot: &ParamSlot, copy: &CopyRules) -> ParamMode {
        match &slot.ty {
            Type::Mut(_, _) => ParamMode::Mut,
            borrowed if borrowed.is_held_as_view() => ParamMode::Ref,
            written if copy.is_small_copy(written) => ParamMode::Copy,
            _ => ParamMode::Own,
        }
    }

    fn lambda(value: &TypedExpr) -> Option<&Rc<TypedLambda>> {
        match &value.kind {
            TypedExprKind::Fn(lambda) => Some(lambda),
            _ => None,
        }
    }

    fn closure_info(lambda: &Rc<TypedLambda>) -> FunctionInfo {
        Self::function_info(lambda, |_| false)
    }

    fn info(lambda: &Rc<TypedLambda>) -> FunctionInfo {
        Self::function_info(lambda, |param| {
            !param.annotated && !matches!(param.ty, Type::Function(..) | Type::Mut(_, _))
        })
    }

    fn function_info(
        lambda: &Rc<TypedLambda>,
        inferable: impl Fn(&TypedBinder) -> bool,
    ) -> FunctionInfo {
        let params = lambda
            .params
            .iter()
            .map(|param| ParamSlot {
                binding: param.binding,
                ty: param.ty.clone(),
                inferable: inferable(param),
            })
            .collect();
        FunctionInfo {
            lambda: Rc::clone(lambda),
            params,
        }
    }
}
