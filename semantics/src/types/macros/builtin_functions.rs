use super::MacroCodeLeaf;
use crate::core::{Builtin, BuiltinSignature, ClosureKind};
use crate::types::ty::Type;
use crate::types::typed::{TypedExpr, TypedExprKind, TypedLeaf};

pub(in crate::types) struct BuiltinFunctions;

impl BuiltinFunctions {
    pub(in crate::types) fn type_as_value(builtin: Builtin) -> Type {
        Self::type_for(builtin, 0)
    }

    pub(in crate::types) fn fit_parameter(value: TypedExpr, parameter: &Type) -> TypedExpr {
        match parameter {
            Type::Function(_, parameters, _) => Self::fit_call(value, parameters.len()),
            _ => value,
        }
    }

    pub(in crate::types) fn fit_call(callee: TypedExpr, argument_count: usize) -> TypedExpr {
        match callee.kind {
            TypedExprKind::Leaf(TypedLeaf::MacroCode(MacroCodeLeaf::Builtin(builtin))) => {
                TypedExpr {
                    ty: Self::type_for(builtin, argument_count),
                    ..callee
                }
            }
            _ => callee,
        }
    }

    fn type_for(builtin: Builtin, argument_count: usize) -> Type {
        let signature = BuiltinSignature::of(builtin);
        let parameters = signature.parameters_for(argument_count);
        Type::Function(
            ClosureKind::Fn,
            parameters.map(Type::Primitive).collect(),
            Box::new(Type::Primitive(signature.result())),
        )
    }
}
