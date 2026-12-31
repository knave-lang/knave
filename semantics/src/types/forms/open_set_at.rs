use super::{OpenSetAtSelection, OpenSetAtTyping, SyntheticCall};
use crate::core::KeyedPath;
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::collections::OpenWrite;
use crate::types::fields::{AccessPath, AccessStep};
use crate::types::synthetic_signature::SyntheticSignature;
use crate::types::synthetic_template::SyntheticTemplate;
use crate::types::ty::Type;
use crate::types::typed::{TypedAssignment, TypedExpr};

pub(in crate::types) struct OpenSetAt<'e> {
    path: &'e KeyedPath,
    span: Span,
}

impl<'e> OpenSetAt<'e> {
    const ONE_KEY: usize = 1;

    pub(in crate::types) fn new(path: &'e KeyedPath, span: Span) -> Self {
        Self { path, span }
    }

    pub(in crate::types) fn targets<C: OpenSetAtSelection>(
        context: &C,
        path: &KeyedPath,
        value: &TypedExpr,
    ) -> bool {
        path.steps.len() == Self::ONE_KEY
            && !context.is_vector_base(value.span)
            && !context.defaults_literal_parameters()
            && context.is_open(&context.resolve(&value.ty))
    }

    pub(in crate::types) fn type_with<C: OpenSetAtTyping>(
        &self,
        context: &mut C,
        value: TypedExpr,
    ) -> Result<TypedExpr, Diagnostic> {
        let open = OpenWrite {
            collection: value.ty.clone(),
            key: context.fresh(),
            item: context.fresh(),
            span: value.span,
        };
        let parameters = vec![
            Type::mutable(open.collection.clone()),
            open.key.clone(),
            open.item.clone(),
        ];
        context.defer_open_write(open);
        let path = TypedAssignment::key_positions(&AccessPath::new(vec![AccessStep::Index(())]));
        let template = SyntheticTemplate::set_at(&path);
        let arguments = self.path.keys_and_item();
        let call = SyntheticCall {
            signature: SyntheticSignature {
                template: &template,
                parameters,
                result: Type::unit(),
            },
            value,
            arguments: &arguments,
            span: self.span,
        };
        context.type_place_write(call, path)
    }
}

#[cfg(test)]
mod tests {
    use super::OpenSetAt;
    use crate::core::{Expr, KeyedPath, Literal, PathStep};
    use crate::diagnostic::Diagnostic;
    use crate::source::Span;
    use crate::types::collections::OpenWrite;
    use crate::types::fields::AccessPath;
    use crate::types::forms::collection_fixtures::CollectionFixtures;
    use crate::types::forms::form_fixtures::FormFixtures;
    use crate::types::forms::{
        LiteralParameterDefaults, OpenUnknowns, OpenWrites, PlaceWrites, SyntheticCall,
        UnknownResolution, Unknowns, VectorBases,
    };
    use crate::types::ty::Type;
    use crate::types::typed::TypedExpr;

    struct OpenFixture {
        vector_base: bool,
        defaults_literals: bool,
        open: bool,
        unknowns: Vec<Type>,
        deferred: Vec<OpenWrite>,
        calls: Vec<WriteCall>,
    }

    struct WriteCall {
        template: String,
        parameters: Vec<Type>,
        result: Type,
        argument_spans: Vec<Span>,
        span: Span,
    }

    impl Default for OpenFixture {
        fn default() -> Self {
            Self {
                vector_base: false,
                defaults_literals: false,
                open: true,
                unknowns: vec![CollectionFixtures::element(), CollectionFixtures::key()],
                deferred: Vec::new(),
                calls: Vec::new(),
            }
        }
    }

    impl OpenFixture {
        const KEY_AT: usize = 1;
        const ITEM_AT: usize = 2;
        const VALUE_AT: usize = 3;

        fn targets(&self, keys: usize) -> bool {
            OpenSetAt::targets(self, &Self::path(keys), &Self::value())
        }

        fn write(&mut self) -> Result<TypedExpr, Diagnostic> {
            let path = Self::path(1);
            OpenSetAt::new(&path, FormFixtures::span()).type_with(self, Self::value())
        }

        fn path(keys: usize) -> KeyedPath {
            KeyedPath {
                value: Box::new(Self::truth()),
                steps: (0..keys)
                    .map(|_| PathStep::Key(Self::truth_at(Self::KEY_AT)))
                    .collect(),
                item: Box::new(Self::truth_at(Self::ITEM_AT)),
            }
        }

        fn truth() -> Expr {
            FormFixtures::leaf(Literal::Bool(true))
        }

        fn truth_at(at: usize) -> Expr {
            FormFixtures::leaf_at(Literal::Bool(true), at)
        }

        fn value() -> TypedExpr {
            TypedExpr {
                span: Self::value_span(),
                ..FormFixtures::typed_leaf(Literal::Bool(true), Self::collection())
            }
        }

        fn value_span() -> Span {
            FormFixtures::span_at(Self::VALUE_AT)
        }

        fn collection() -> Type {
            CollectionFixtures::vector_of(Type::bool())
        }
    }

    impl UnknownResolution for OpenFixture {
        fn resolve(&self, value: &Type) -> Type {
            value.clone()
        }
    }

    impl OpenUnknowns for OpenFixture {
        fn is_open(&self, value: &Type) -> bool {
            self.open && *value == Self::collection()
        }
    }

    impl VectorBases for OpenFixture {
        fn is_vector_base(&self, span: Span) -> bool {
            self.vector_base && span == Self::value_span()
        }
    }

    impl LiteralParameterDefaults for OpenFixture {
        fn defaults_literal_parameters(&self) -> bool {
            self.defaults_literals
        }
    }

    impl Unknowns for OpenFixture {
        fn fresh(&mut self) -> Type {
            self.unknowns
                .pop()
                .expect("the fixture holds an unknown per request")
        }
    }

    impl OpenWrites for OpenFixture {
        fn defer_open_write(&mut self, write: OpenWrite) {
            self.deferred.push(write);
        }
    }

    impl PlaceWrites for OpenFixture {
        fn type_place_write(
            &mut self,
            call: SyntheticCall<'_>,
            _path: AccessPath<usize>,
        ) -> Result<TypedExpr, Diagnostic> {
            self.calls.push(WriteCall {
                template: call.signature.template.to_string(),
                parameters: call.signature.parameters,
                result: call.signature.result,
                argument_spans: call
                    .arguments
                    .iter()
                    .map(|argument| argument.span())
                    .collect(),
                span: call.span,
            });
            Ok(call.value)
        }
    }

    #[test]
    fn a_one_key_write_to_an_open_value_is_open() {
        assert!(OpenFixture::default().targets(1));
    }

    #[test]
    fn a_two_key_write_is_not_open() {
        assert!(!OpenFixture::default().targets(2));
    }

    #[test]
    fn a_write_to_a_vector_base_is_not_open() {
        let fixture = OpenFixture {
            vector_base: true,
            ..Default::default()
        };
        assert!(!fixture.targets(1));
    }

    #[test]
    fn a_write_while_literal_parameters_default_is_not_open() {
        let fixture = OpenFixture {
            defaults_literals: true,
            ..Default::default()
        };
        assert!(!fixture.targets(1));
    }

    #[test]
    fn a_write_to_a_settled_value_is_not_open() {
        let fixture = OpenFixture {
            open: false,
            ..Default::default()
        };
        assert!(!fixture.targets(1));
    }

    #[test]
    fn an_open_write_defers_the_collection_with_a_fresh_key_and_item() {
        let mut fixture = OpenFixture::default();
        let _ = fixture.write();
        let [open] = fixture.deferred.as_slice() else {
            panic!("an open write defers one write");
        };
        assert_eq!(open.collection, OpenFixture::collection());
        assert_eq!(open.key, CollectionFixtures::key());
        assert_eq!(open.item, CollectionFixtures::element());
        assert_eq!(open.span, OpenFixture::value_span());
    }

    #[test]
    fn an_open_write_passes_the_mutable_collection_then_the_key_and_item() {
        let mut fixture = OpenFixture::default();
        let _ = fixture.write();
        let expected = vec![
            Type::mutable(OpenFixture::collection()),
            CollectionFixtures::key(),
            CollectionFixtures::element(),
        ];
        assert!(matches!(fixture.calls.as_slice(), [call] if call.parameters == expected));
    }

    #[test]
    fn an_open_write_calls_the_one_key_set_at_template_for_unit() {
        let mut fixture = OpenFixture::default();
        let _ = fixture.write();
        let expected = "{0}[{index 1}] = {2}";
        assert!(matches!(
            fixture.calls.as_slice(),
            [call] if call.template == expected && call.result == Type::unit()
        ));
    }

    #[test]
    fn an_open_write_passes_the_key_then_the_item() {
        let mut fixture = OpenFixture::default();
        let _ = fixture.write();
        let expected = [
            FormFixtures::span_at(OpenFixture::KEY_AT),
            FormFixtures::span_at(OpenFixture::ITEM_AT),
        ];
        assert!(matches!(fixture.calls.as_slice(), [call] if call.argument_spans == expected));
    }

    #[test]
    fn an_open_write_calls_at_the_span_of_the_whole_write() {
        let mut fixture = OpenFixture::default();
        let _ = fixture.write();
        assert!(matches!(fixture.calls.as_slice(), [call] if call.span == FormFixtures::span()));
    }
}
