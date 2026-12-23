use super::passed_query::PassedQuery;
use super::{MapWriteTyping, SyntheticCall};
use crate::core::KeyedPath;
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::collection::Collection;
use crate::types::problems::TypeProblems;
use crate::types::synthetic_signature::SyntheticSignature;
use crate::types::synthetic_template::SyntheticTemplate;
use crate::types::ty::Type;
use crate::types::typed::AssignmentPath;
use crate::types::typed::TypedExpr;

pub(in crate::types) struct MapWrite<'e> {
    path: &'e KeyedPath,
    span: Span,
}

impl<'e> MapWrite<'e> {
    pub(in crate::types) fn new(path: &'e KeyedPath, span: Span) -> Self {
        Self { path, span }
    }

    pub(in crate::types) fn type_with<C: MapWriteTyping>(
        &self,
        context: &mut C,
        value: TypedExpr,
        map: Collection,
    ) -> Result<TypedExpr, Diagnostic> {
        context.require_map_key(&map, value.span);
        let [key] = self.path.keys.as_slice() else {
            let found = self.path.keys.len();
            return Err(TypeProblems::wrong_argument_count(1, found, self.span));
        };
        let query_parameter = Type::shared(context.fresh());
        let parameters = vec![
            Type::mutable(map.ty().clone()),
            query_parameter.clone(),
            map.value().clone(),
        ];
        let arguments = self.path.keys_and_item();
        let call = SyntheticCall {
            signature: SyntheticSignature {
                template: SyntheticTemplate::SET_AT_KEY.text(),
                parameters,
                result: Type::unit(),
            },
            value,
            arguments: &arguments,
            span: self.span,
        };
        let write = context.type_place_write(call, AssignmentPath::MapEntry)?;
        let argument = PassedQuery::of(&write).type_for(query_parameter);
        context.require_key_borrow(&map, &argument, key.span());
        Ok(write)
    }
}

#[cfg(test)]
mod tests {
    use super::MapWrite;
    use crate::core::{Expr, KeyedPath, Literal};
    use crate::diagnostic::Diagnostic;
    use crate::source::Span;
    use crate::types::collection::Collection;
    use crate::types::forms::collection_fixtures::CollectionFixtures;
    use crate::types::forms::form_fixtures::FormFixtures;
    use crate::types::forms::{KeyBorrows, MapKeys, PlaceWrites, SyntheticCall, Unknowns};
    use crate::types::ty::Type;
    use crate::types::typed::{
        AssignmentPath, Borrow, TypedArgument, TypedAssignment, TypedExpr, TypedExprKind,
    };

    #[derive(Default)]
    struct MapFixture {
        required_keys: usize,
        parameters: Vec<Vec<Type>>,
        borrows_checked: Vec<Type>,
    }

    impl MapFixture {
        fn write(&mut self, keys: usize) -> Result<TypedExpr, Diagnostic> {
            let path = KeyedPath {
                value: Box::new(Self::truth()),
                keys: (0..keys).map(|_| Self::truth()).collect(),
                item: Box::new(Self::truth()),
            };
            let map = CollectionFixtures::new().collection(&CollectionFixtures::map());
            let value = FormFixtures::typed_leaf(Literal::Bool(true), CollectionFixtures::map());
            MapWrite::new(&path, FormFixtures::span()).type_with(self, value, map)
        }

        fn collapsed_argument(ty: Type) -> TypedArgument {
            TypedArgument {
                value: FormFixtures::typed_leaf(Literal::Bool(true), ty),
                borrow: Borrow::Collapse(1),
            }
        }

        fn truth() -> Expr {
            FormFixtures::leaf(Literal::Bool(true))
        }
    }

    impl MapKeys for MapFixture {
        fn require_map_key(&mut self, _map: &Collection, _span: Span) {
            self.required_keys += 1;
        }
    }

    impl KeyBorrows for MapFixture {
        fn require_key_borrow(&mut self, _map: &Collection, query: &Type, _span: Span) {
            self.borrows_checked.push(query.clone());
        }
    }

    impl Unknowns for MapFixture {
        fn fresh(&mut self) -> Type {
            CollectionFixtures::element()
        }
    }

    impl PlaceWrites for MapFixture {
        fn type_place_write(
            &mut self,
            call: SyntheticCall<'_>,
            path: AssignmentPath,
        ) -> Result<TypedExpr, Diagnostic> {
            self.parameters.push(call.signature.parameters);
            let arguments = vec![
                Self::collapsed_argument(CollectionFixtures::map()),
                Self::collapsed_argument(CollectionFixtures::key()),
            ];
            let write = TypedAssignment::new(path, call.value.clone(), arguments);
            Ok(TypedExpr {
                kind: TypedExprKind::Assign(Box::new(write)),
                ..call.value
            })
        }
    }

    #[test]
    fn a_map_write_requires_its_key_bounds() {
        let mut fixture = MapFixture::default();
        let _ = fixture.write(1);
        assert_eq!(fixture.required_keys, 1);
    }

    #[test]
    fn a_map_write_takes_one_key() {
        assert!(MapFixture::default().write(2).is_err());
    }

    #[test]
    fn a_map_write_passes_the_map_a_borrowed_query_and_a_value() {
        let mut fixture = MapFixture::default();
        let _ = fixture.write(1);
        let expected = vec![
            Type::mutable(CollectionFixtures::map()),
            Type::shared(CollectionFixtures::element()),
            Type::bool(),
        ];
        assert_eq!(fixture.parameters, [expected]);
    }

    #[test]
    fn a_map_write_checks_the_borrow_of_its_query() {
        let mut fixture = MapFixture::default();
        let _ = fixture.write(1);
        assert_eq!(
            fixture.borrows_checked,
            [Type::shared(CollectionFixtures::element())]
        );
    }
}
