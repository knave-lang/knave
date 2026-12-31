use super::MacroCodeLeaf;
use crate::core::{Builtin, BuiltinSignature, ClosureKind};
use crate::types::forms::Unknowns;
use crate::types::generalization::NeverResult;
use crate::types::ty::Type;
use crate::types::typed::{TypedExpr, TypedExprKind, TypedLeaf};

pub(in crate::types) struct BuiltinFunctions;

impl BuiltinFunctions {
    pub(in crate::types) fn type_as_value<C: Unknowns>(context: &mut C, builtin: Builtin) -> Type {
        let result = Type::Primitive(BuiltinSignature::of(builtin).result());
        let written = Self::type_for(builtin, 0, Box::new(result));
        NeverResult::opened(written, || context.fresh())
    }

    pub(in crate::types) fn fit_parameter(value: TypedExpr, parameter: &Type) -> TypedExpr {
        match parameter {
            Type::Function(_, parameters, _) => Self::fit_call(value, parameters.len()),
            _ => value,
        }
    }

    pub(in crate::types) fn fit_call(callee: TypedExpr, argument_count: usize) -> TypedExpr {
        match (&callee.kind, &callee.ty) {
            (
                TypedExprKind::Leaf(TypedLeaf::MacroCode(MacroCodeLeaf::Builtin(builtin))),
                Type::Function(_, _, result),
            ) => TypedExpr {
                ty: Self::type_for(*builtin, argument_count, result.clone()),
                ..callee
            },
            _ => callee,
        }
    }

    fn type_for(builtin: Builtin, argument_count: usize, result: Box<Type>) -> Type {
        let signature = BuiltinSignature::of(builtin);
        let parameters = signature.parameters_for(argument_count);
        Type::Function(
            ClosureKind::Fn,
            parameters.map(Type::Primitive).collect(),
            result,
        )
    }
}
