use rustc_hash::FxHashMap;

use super::open_round_end::OpenRoundEnd;
use super::ty::Type;
use super::type_slots::TypeSlots;
use super::typed::{TypedDefinition, TypedExpr};
use super::typing_records::TypingRecords;
use super::unifier::Unifier;
use crate::core::BindingId;

pub(super) struct FixedTypes<'u> {
    unifier: &'u Unifier,
}

impl<'u> FixedTypes<'u> {
    pub(super) fn new(unifier: &'u Unifier) -> Self {
        Self { unifier }
    }

    pub(super) fn rewrite_fixed(
        &self,
        round_end: &OpenRoundEnd,
        definitions: &mut FxHashMap<BindingId, TypedDefinition>,
        records: &mut TypingRecords,
    ) {
        if round_end.fixed_later {
            self.rewrite(definitions, records);
        }
    }

    fn rewrite(
        &self,
        definitions: &mut FxHashMap<BindingId, TypedDefinition>,
        records: &mut TypingRecords,
    ) {
        for definition in definitions.values_mut() {
            self.resolve(&mut definition.scheme.body);
            self.expr(&mut definition.value);
        }
        for closure in &mut records.closure_types {
            self.resolve(&mut closure.ty);
        }
        for operand in records.type_texts.operands_mut() {
            self.expr(operand);
        }
    }

    fn expr(&self, expr: &mut TypedExpr) {
        TypeSlots::of(expr).visit(&mut |_, ty| self.resolve(ty));
        for child in expr.children_mut() {
            self.expr(child);
        }
    }

    fn resolve(&self, ty: &mut Type) {
        *ty = self.unifier.resolve(ty);
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use rustc_hash::FxHashMap;

    use super::FixedTypes;
    use crate::core::{BindingId, PrimitiveType};
    use crate::types::generalization::GeneralizationFixture;
    use crate::types::templates::TemplateBorrows;
    use crate::types::ty::{Scheme, TypeVar};
    use crate::types::type_text::TypeTextOperand;
    use crate::types::typed::{
        ClosureType, TypedBlock, TypedDefinition, TypedExpr, TypedExprKind, TypedLambda,
        WrappedFunction,
    };
    use crate::types::typing_records::TypingRecords;
    use crate::types::unifier::Unifier;
    use crate::types::{ClosureFacts, ClosureKind, Type};

    struct FixedTypesFixture {
        unifier: Unifier,
        item: TypeVar,
    }

    impl FixedTypesFixture {
        fn new() -> Self {
            let mut unifier = Unifier::default();
            let Type::Var(item) = unifier.fresh() else {
                unreachable!("fresh makes a variable")
            };
            Self { unifier, item }
        }

        fn fix_item(&mut self) {
            self.unifier.bind(self.item, Self::fixed());
        }

        fn open_function(&self) -> Type {
            Self::function(Type::Var(self.item))
        }

        fn fixed_function() -> Type {
            Self::function(Self::fixed())
        }

        fn function(item: Type) -> Type {
            Type::Function(ClosureKind::Fn, vec![item.clone()], Box::new(item))
        }

        fn fixed() -> Type {
            Type::Primitive(PrimitiveType::I64)
        }

        fn wrapping_definition(&self) -> TypedDefinition {
            let lambda = TypedLambda {
                params: Vec::new(),
                body: TypedBlock { items: Vec::new() },
                wraps: Some(WrappedFunction {
                    binding: GeneralizationFixture::named_binding(),
                    ty: self.open_function(),
                }),
                kind: ClosureKind::Fn,
                facts: ClosureFacts::default(),
            };
            TypedDefinition {
                binding: GeneralizationFixture::named_binding(),
                scheme: Scheme {
                    lifetimes: Vec::new(),
                    params: Vec::new(),
                    body: self.open_function(),
                },
                value: TypedExpr {
                    kind: TypedExprKind::Fn(Rc::new(lambda)),
                    ty: self.open_function(),
                    span: GeneralizationFixture::span(),
                },
                span: GeneralizationFixture::span(),
                written_result: false,
            }
        }

        fn rewrite(
            &self,
            definitions: &mut FxHashMap<BindingId, TypedDefinition>,
            records: &mut TypingRecords,
        ) {
            FixedTypes::new(&self.unifier).rewrite(definitions, records);
        }

        fn records() -> TypingRecords {
            TypingRecords::new(TemplateBorrows::default())
        }
    }

    #[test]
    fn a_recorded_closure_takes_its_fixed_type() {
        let mut fixture = FixedTypesFixture::new();
        let mut records = FixedTypesFixture::records();
        records.closure_types.push(ClosureType {
            definition: GeneralizationFixture::named_binding(),
            ty: fixture.open_function(),
        });
        fixture.fix_item();
        fixture.rewrite(&mut FxHashMap::default(), &mut records);
        assert_eq!(
            records.closure_types[0].ty,
            FixedTypesFixture::fixed_function()
        );
    }

    #[test]
    fn a_kept_type_text_operand_takes_its_fixed_type() {
        let mut fixture = FixedTypesFixture::new();
        let mut records = FixedTypesFixture::records();
        let definition = fixture.wrapping_definition();
        let binding = definition.binding;
        let operand = TypeTextOperand {
            form: definition.span,
            value: definition.value,
        };
        records.type_texts.keep_operands(binding, vec![operand]);
        fixture.fix_item();
        fixture.rewrite(&mut FxHashMap::default(), &mut records);
        let operand = &records.type_texts.operands_of(binding)[0];
        assert_eq!(operand.value.ty, FixedTypesFixture::fixed_function());
    }

    #[test]
    fn a_wrapped_function_takes_its_fixed_type() {
        let mut fixture = FixedTypesFixture::new();
        let definition = fixture.wrapping_definition();
        let mut definitions = FxHashMap::from_iter([(definition.binding, definition)]);
        fixture.fix_item();
        fixture.rewrite(&mut definitions, &mut FixedTypesFixture::records());
        let value = &definitions[&GeneralizationFixture::named_binding()].value;
        let (_, wrapped) = value.function_value().expect("the value wraps a function");
        assert_eq!(*wrapped, FixedTypesFixture::fixed_function());
    }
}
