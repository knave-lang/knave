use std::rc::Rc;

use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::types::{
    ClosureKind, GenericId, GenericParam, StoringConstructor, StructDefinition, Type,
    TypeDeclarations, TypedBodyItem, TypedDefinition, TypedExpr, TypedExprKind, TypedLambda,
    TypedProgram, TypedStructExpr,
};

pub(super) struct PinnedConstructor<'p> {
    definition: &'p TypedDefinition,
    constructor: StoringConstructor<'p>,
    structure: &'p StructDefinition,
}

impl<'p> PinnedConstructor<'p> {
    pub(super) fn of(definition: &'p TypedDefinition, types: &'p TypeDeclarations) -> Option<Self> {
        let constructor = StoringConstructor::of(definition)?;
        let pinned = Self {
            definition,
            structure: types.structs().get(constructor.owner())?,
            constructor,
        };
        (!pinned.function_params().is_empty()).then_some(pinned)
    }

    pub(super) fn function_params(&self) -> Vec<&'p GenericParam> {
        (self.function_arguments())
            .map(|(param, _)| param)
            .collect()
    }

    pub(super) fn params_of_functions_in_two_fields(&self) -> Vec<&'p GenericParam> {
        (self.function_arguments())
            .filter(|(_, argument)| matches!(argument, Type::Function(..)))
            .map(|(param, _)| param)
            .filter(|param| self.stores_directly(param) && self.fields_that_mention(param) > 1)
            .collect()
    }

    fn function_arguments(&self) -> impl Iterator<Item = (&'p GenericParam, &'p Type)> {
        (self
            .structure
            .params
            .iter()
            .zip(self.constructor.built().ty.parts()))
        .filter(|(_, argument)| argument.holds_function())
    }

    fn stores_directly(&self, param: &GenericParam) -> bool {
        (self.structure.fields.iter())
            .any(|(_, field)| matches!(field, Type::Generic(id) if *id == param.id))
    }

    fn fields_that_mention(&self, param: &GenericParam) -> usize {
        (self.structure.fields.iter())
            .filter(|(_, field)| field.mentions(param.id))
            .count()
    }

    pub(super) fn borrows_beside_a_function(&self, program: &TypedProgram) -> bool {
        let parameters = self.definition.scheme.body.parameters().unwrap_or_default();
        let is_function = |ty: &Type| matches!(ty, Type::Function(..));
        parameters.iter().any(is_function)
            && (parameters.iter()).any(|parameter| Self::carries_a_borrow(program, parameter))
    }

    fn carries_a_borrow(program: &TypedProgram, parameter: &Type) -> bool {
        match parameter {
            Type::Function(_, _, result) => program.function_type_returns_borrow(result),
            held => program.type_holds_borrow(held),
        }
    }

    pub(super) fn generic_in(&self, params: Vec<&'p GenericParam>) -> TypedDefinition {
        let built = self.generic_holder(&params);
        let stored = self.generic_parameters(&built);
        let mut generic = self.definition.clone();
        if let TypedExprKind::Fn(lambda) = &mut generic.value.kind {
            Self::retype(Rc::make_mut(lambda), &built, &stored);
        }
        generic.scheme.body = self.signature(built, &stored);
        generic.value.ty = generic.scheme.body.clone();
        generic.scheme.params = params.into_iter().cloned().collect();
        generic
    }

    fn generic_holder(&self, params: &[&GenericParam]) -> Type {
        let kept: FxHashMap<GenericId, Type> = (self.structure.params.iter())
            .map(|param| param.id)
            .zip(self.constructor.built().ty.parts().into_iter().cloned())
            .filter(|(generic, _)| params.iter().all(|param| param.id != *generic))
            .collect();
        let arguments = (self.structure.params.iter())
            .map(|param| Type::Generic(param.id).substitute(&kept))
            .collect();
        Type::Named(self.constructor.owner(), arguments)
    }

    fn generic_parameters(&self, built: &Type) -> FxHashMap<BindingId, Type> {
        let arguments: Vec<Type> = built.parts().into_iter().cloned().collect();
        (self.constructor.stored().iter())
            .filter_map(|(label, stored)| {
                let field = (self.structure).instantiated_field(&label.name, &arguments)?;
                Some((*stored, field))
            })
            .collect()
    }

    fn retype(lambda: &mut TypedLambda, built: &Type, stored: &FxHashMap<BindingId, Type>) {
        for param in &mut lambda.params {
            if let Some(ty) = stored.get(&param.binding) {
                param.ty = ty.clone();
            }
        }
        for item in &mut lambda.body.items {
            if let TypedBodyItem::Expr(tail) = item {
                Self::retype_built(tail, built, stored);
            }
        }
    }

    fn retype_built(tail: &mut TypedExpr, built: &Type, stored: &FxHashMap<BindingId, Type>) {
        tail.ty = built.clone();
        if let TypedExprKind::Struct(TypedStructExpr::New(_, fields)) = &mut tail.kind {
            for (_, value) in fields {
                if let Some(ty) =
                    StoringConstructor::stored_local(value).and_then(|param| stored.get(&param))
                {
                    value.ty = ty.clone();
                }
            }
        }
    }

    fn signature(&self, built: Type, stored: &FxHashMap<BindingId, Type>) -> Type {
        let declared = self.definition.scheme.body.parameters().unwrap_or_default();
        let parameters = (self.constructor.lambda().params.iter().zip(declared))
            .map(|(param, ty)| stored.get(&param.binding).unwrap_or(ty).clone())
            .collect();
        Type::Function(ClosureKind::Fn, parameters, Box::new(built))
    }
}
