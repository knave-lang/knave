use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::{Type, TypedDefinition, TypedExprKind, TypedLambda, TypedProgram};

pub struct PointerSignature {
    pub parameters: FxHashSet<BindingId>,
    pub returns_function: bool,
}

struct SignatureFunctions<'t> {
    passed: Vec<(BindingId, &'t Type)>,
    held: Vec<&'t Type>,
    returned: Vec<&'t Type>,
}

impl PointerSignature {
    pub(super) fn of(program: &TypedProgram, definition: &TypedDefinition) -> Option<Self> {
        let TypedExprKind::Fn(lambda) = &definition.value.kind else {
            return None;
        };
        let Type::Function(_, _, result) = &definition.value.ty else {
            return None;
        };
        let functions = SignatureFunctions::of(lambda, result);
        let signature = Self {
            parameters: functions.passed_beside_their_type(),
            returns_function: !functions.returned.is_empty(),
        };
        (signature.writes_a_pointer()
            && functions.returns_only_what_it_takes()
            && !(signature.returns_function && Self::hides_result(program, lambda, result)))
        .then_some(signature)
    }

    fn writes_a_pointer(&self) -> bool {
        self.returns_function || !self.parameters.is_empty()
    }

    fn hides_result(program: &TypedProgram, lambda: &TypedLambda, result: &Type) -> bool {
        let is_lent = (lambda.params.iter()).any(|param| program.type_holds_borrow(&param.ty));
        let holds_static_borrow = program.type_holds_borrow(result) && !is_lent;
        holds_static_borrow || Self::holds_opaque_type(program, result)
    }

    fn holds_opaque_type(program: &TypedProgram, ty: &Type) -> bool {
        let rust_types = program.declarations.types().rust_types();
        matches!(ty, Type::Named(binding, _) if rust_types.is_opaque(*binding))
            || (ty.parts().into_iter()).any(|part| Self::holds_opaque_type(program, part))
    }
}

impl<'t> SignatureFunctions<'t> {
    fn of(lambda: &'t TypedLambda, result: &'t Type) -> Self {
        let (passed, holders): (Vec<_>, Vec<_>) = (lambda.params.iter())
            .map(|param| (param.binding, &param.ty))
            .partition(|(_, ty)| matches!(ty, Type::Function(..)));
        Self {
            passed,
            held: (holders.into_iter())
                .flat_map(|(_, ty)| Self::within(ty))
                .collect(),
            returned: Self::within(result),
        }
    }

    fn within(ty: &'t Type) -> Vec<&'t Type> {
        match ty {
            Type::Function(..) => vec![ty],
            _ => ty.parts().into_iter().flat_map(Self::within).collect(),
        }
    }

    fn passed_beside_their_type(&self) -> FxHashSet<BindingId> {
        (self.passed.iter())
            .filter(|(_, ty)| Self::contains(&self.held, ty) || Self::contains(&self.returned, ty))
            .map(|(binding, _)| *binding)
            .collect()
    }

    fn returns_only_what_it_takes(&self) -> bool {
        let passed: Vec<&Type> = self.passed.iter().map(|(_, ty)| *ty).collect();
        (self.returned.iter())
            .all(|ty| Self::contains(&passed, ty) || Self::contains(&self.held, ty))
    }

    fn contains(functions: &[&Type], function: &Type) -> bool {
        functions
            .iter()
            .any(|other| other.parts() == function.parts())
    }
}
