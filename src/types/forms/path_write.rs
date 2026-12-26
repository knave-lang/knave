use super::passed_query::PassedQuery;
use super::place_type::PlaceType;
use super::walked_path::WalkedPath;
use super::{PathWriteTyping, SyntheticCall};
use crate::core::KeyedPath;
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::collection::Collection;
use crate::types::fields::AccessStep;
use crate::types::synthetic_signature::SyntheticSignature;
use crate::types::synthetic_template::SyntheticTemplate;
use crate::types::ty::Type;
use crate::types::typed::{TypedExpr, TypedExprKind};

pub(in crate::types) struct PathWrite<'e> {
    path: &'e KeyedPath,
    span: Span,
}

impl<'e> PathWrite<'e> {
    pub(in crate::types) fn new(path: &'e KeyedPath, span: Span) -> Self {
        Self { path, span }
    }

    pub(in crate::types) fn type_with<C: PathWriteTyping>(
        &self,
        context: &mut C,
        value: TypedExpr,
        collection: Collection,
    ) -> Result<TypedExpr, Diagnostic> {
        let base = PlaceType {
            ty: collection.ty().clone(),
            span: value.span,
        };
        let walked = context.walk_path(&self.path.steps, base)?;
        if let Some(map) = &walked.map {
            context.require_map_key(map, value.span);
        }
        let query = Type::shared(context.fresh());
        let template = SyntheticTemplate::set_at(&walked.access);
        let arguments = self.path.keys_and_item();
        let call = SyntheticCall {
            signature: SyntheticSignature {
                template: &template,
                parameters: Self::parameters(context, &collection, (&walked, &query)),
                result: Type::unit(),
            },
            value,
            arguments: &arguments,
            span: self.span,
        };
        let write = context.type_place_write(call, walked.access)?;
        if let Some(map) = &walked.map {
            Self::require_key_borrow(context, map, (&write, query));
        }
        Ok(write)
    }

    fn parameters<C: PathWriteTyping>(
        context: &C,
        collection: &Collection,
        (walked, query): (&WalkedPath, &Type),
    ) -> Vec<Type> {
        let mut parameters = vec![Type::mutable(Self::target(context, collection))];
        parameters.extend(walked.access.steps().iter().filter_map(|step| match step {
            AccessStep::Field(..) => None,
            AccessStep::Index => Some(Collection::INDEX),
            AccessStep::MapKey => Some(query.clone()),
        }));
        parameters.push(walked.item.clone());
        parameters
    }

    fn target<C: PathWriteTyping>(context: &C, collection: &Collection) -> Type {
        if collection.is_map() {
            collection.ty().clone()
        } else {
            context.slice_of(collection.value().clone())
        }
    }

    fn require_key_borrow<C: PathWriteTyping>(
        context: &mut C,
        map: &Collection,
        (write, query): (&TypedExpr, Type),
    ) {
        let TypedExprKind::Assign(assignment) = &write.kind else {
            unreachable!("a place write types as an assignment")
        };
        let key = (assignment.keys().last()).expect("a path into a map ends at its key");
        let argument = PassedQuery::new(key).type_for(query);
        context.require_key_borrow(map, &argument, key.value.span);
    }
}

#[cfg(test)]
mod tests {
    use super::PathWrite;
    use crate::core::{Literal, PathStep};
    use crate::diagnostic::Diagnostic;
    use crate::source::Span;
    use crate::types::collection::Collection;
    use crate::types::fields::{AccessPath, AccessStep};
    use crate::types::forms::collection_fixtures::CollectionFixtures;
    use crate::types::forms::form_fixtures::FormFixtures;
    use crate::types::forms::{
        KeyBorrows, MapKeys, PathWalks, PlaceType, PlaceWrites, SliceShapes, SyntheticCall,
        Unknowns, WalkedPath,
    };
    use crate::types::ty::Type;
    use crate::types::typed::{Borrow, TypedArgument, TypedAssignment, TypedExpr, TypedExprKind};

    #[derive(Default)]
    struct PathFixture {
        collections: CollectionFixtures,
        required_keys: usize,
        calls: Vec<(String, Vec<Type>, Type)>,
        borrows_checked: Vec<Type>,
    }

    impl PathFixture {
        fn write(&mut self, base: Type, keys: usize) -> Result<TypedExpr, Diagnostic> {
            let collection = self.collections.collection(&base);
            let value = FormFixtures::typed_leaf(Literal::Bool(true), base);
            let path = FormFixtures::keyed_path(keys);
            PathWrite::new(&path, FormFixtures::span()).type_with(self, value, collection)
        }

        fn argument(ty: Type) -> TypedArgument {
            TypedArgument {
                value: FormFixtures::typed_leaf(Literal::Bool(true), ty),
                borrow: Borrow::Collapse(1),
            }
        }

        fn vector() -> Type {
            CollectionFixtures::vector_of(Type::bool())
        }
    }

    impl PathWalks for PathFixture {
        fn walk_path(
            &mut self,
            steps: &[PathStep],
            base: PlaceType,
        ) -> Result<WalkedPath, Diagnostic> {
            let map = (self.collections.collection_of(&base.ty)).filter(Collection::is_map);
            let last = match map {
                Some(_) => AccessStep::MapKey,
                None => AccessStep::Index,
            };
            let mut access = vec![AccessStep::Index; steps.len() - 1];
            access.push(last);
            Ok(WalkedPath {
                access: AccessPath::new(access),
                map,
                item: Type::bool(),
            })
        }
    }

    impl MapKeys for PathFixture {
        fn require_map_key(&mut self, _map: &Collection, _span: Span) {
            self.required_keys += 1;
        }
    }

    impl KeyBorrows for PathFixture {
        fn require_key_borrow(&mut self, _map: &Collection, query: &Type, _span: Span) {
            self.borrows_checked.push(query.clone());
        }
    }

    impl Unknowns for PathFixture {
        fn fresh(&mut self) -> Type {
            CollectionFixtures::element()
        }
    }

    impl SliceShapes for PathFixture {
        fn slice_of(&self, element: Type) -> Type {
            CollectionFixtures::slice_of(element)
        }
    }

    impl PlaceWrites for PathFixture {
        fn type_place_write(
            &mut self,
            call: SyntheticCall<'_>,
            path: AccessPath,
        ) -> Result<TypedExpr, Diagnostic> {
            let parameters = call.signature.parameters;
            let arguments = parameters.iter().cloned().map(Self::argument).collect();
            let write = TypedAssignment::new(path, call.value.clone(), arguments);
            let template = call.signature.template.to_string();
            self.calls
                .push((template, parameters, call.signature.result));
            Ok(TypedExpr {
                kind: TypedExprKind::Assign(Box::new(write)),
                ..call.value
            })
        }
    }

    #[test]
    fn a_write_through_indexes_passes_a_slice_an_index_per_key_and_the_item() {
        let mut fixture = PathFixture::default();
        let _ = fixture.write(PathFixture::vector(), 2);
        let expected = (
            "{0}[{index 1}][{index 2}] = {3}".to_string(),
            vec![
                Type::mutable(CollectionFixtures::slice_of(Type::bool())),
                Collection::INDEX,
                Collection::INDEX,
                Type::bool(),
            ],
            Type::unit(),
        );
        assert_eq!(fixture.calls, [expected]);
    }

    #[test]
    fn a_write_through_indexes_requires_no_map_key() {
        let mut fixture = PathFixture::default();
        let _ = fixture.write(PathFixture::vector(), 1);
        assert_eq!(fixture.required_keys, 0);
        assert!(fixture.borrows_checked.is_empty());
    }

    #[test]
    fn a_write_at_a_map_key_passes_the_map_a_borrowed_query_and_a_value() {
        let mut fixture = PathFixture::default();
        let _ = fixture.write(CollectionFixtures::map(), 1);
        let expected = (
            "*{0}.get_mut({1}).unwrap() = {2}".to_string(),
            vec![
                Type::mutable(CollectionFixtures::map()),
                Type::shared(CollectionFixtures::element()),
                Type::bool(),
            ],
            Type::unit(),
        );
        assert_eq!(fixture.calls, [expected]);
    }

    #[test]
    fn a_write_at_a_map_key_requires_the_key_bounds() {
        let mut fixture = PathFixture::default();
        let _ = fixture.write(CollectionFixtures::map(), 1);
        assert_eq!(fixture.required_keys, 1);
    }

    #[test]
    fn a_write_at_a_map_key_checks_the_borrow_of_the_last_key() {
        let mut fixture = PathFixture::default();
        let _ = fixture.write(CollectionFixtures::map(), 2);
        assert_eq!(
            fixture.borrows_checked,
            [Type::shared(CollectionFixtures::element())]
        );
    }
}
