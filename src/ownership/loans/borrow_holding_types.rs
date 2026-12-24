use super::shared_layers::SharedLayers;
use super::type_memo::TypeMemo;
use crate::core::BindingId;
use crate::types::{BorrowingTypes, PassedCall, Pipelines, Type, TypedExpr, TypedProgram};

pub struct BorrowHoldingTypes<'p> {
    program: &'p TypedProgram,
    pipelines: Pipelines<'p>,
    layers: SharedLayers<'p>,
    included: TypeMemo,
}

impl<'p> BorrowHoldingTypes<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            pipelines: Pipelines::new(program.declarations.types().rust_types()),
            layers: SharedLayers::new(program),
            included: TypeMemo::default(),
        }
    }

    pub fn include(&self, ty: &Type) -> bool {
        !Self::is_a_scalar(ty)
            && (self.included).answer(ty, |ty| {
                self.can_keep_a_closure(ty) || self.keeps_a_borrow(ty)
            })
    }

    pub fn include_the_result_of(&self, callee: &TypedExpr) -> bool {
        matches!(&callee.ty, Type::Function(_, _, result) if self.include(result))
    }

    fn is_a_scalar(ty: &Type) -> bool {
        matches!(ty, Type::Primitive(_)) && !ty.is_held_as_view()
    }

    fn keeps_a_borrow(&self, ty: &Type) -> bool {
        BorrowingTypes::of(self.program).keeps_borrow(ty) || self.layers.exist_in(ty)
    }

    pub fn is_defined_with_a_borrow(&self, name: BindingId) -> bool {
        self.program.definition_holds_borrow(name)
    }

    pub fn is_collected(&self, value: &TypedExpr) -> bool {
        PassedCall::of(value).is_some_and(|call| {
            (call.arguments.iter()).any(|argument| self.is_iterator(&argument.value.ty))
        })
    }

    pub fn is_iterator(&self, ty: &Type) -> bool {
        self.pipelines.is_pipeline(ty)
    }

    pub fn can_keep_a_closure(&self, ty: &Type) -> bool {
        self.pipelines.may_hold_a_closure(ty)
    }
}

#[cfg(test)]
mod tests {
    use super::BorrowHoldingTypes;
    use crate::core::PrimitiveType;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::types::Type;

    #[test]
    fn text_held_as_a_view_can_hold_a_borrow_and_a_number_cannot() {
        let source = LambdaSource::new("(defn main () (println 1))");
        let holding = BorrowHoldingTypes::new(source.program());
        assert!(holding.include(&Type::Primitive(PrimitiveType::Str)));
        assert!(!holding.include(&Type::Primitive(PrimitiveType::I64)));
    }
}
