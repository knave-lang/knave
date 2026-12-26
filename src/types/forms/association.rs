use super::place_type::PlaceType;
use super::walked_path::WalkedPath;
use super::{AssociationTyping, ExpressionForm};
use crate::core::{Expr, KeyedPath};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::collection::Collection;
use crate::types::expectation::Expectation;
use crate::types::fields::AccessStep;
use crate::types::typed::{TypedExpr, TypedExprKind, TypedPath};

pub(in crate::types) struct Association<'e> {
    path: &'e KeyedPath,
    span: Span,
}

impl<'e> Association<'e> {
    pub(in crate::types) fn new(path: &'e KeyedPath, span: Span) -> Self {
        Self { path, span }
    }

    fn type_keys<C: AssociationTyping>(
        &self,
        context: &mut C,
        walked: &WalkedPath,
    ) -> Result<Vec<TypedExpr>, Diagnostic> {
        (walked.access.with_keys(self.path.keys()))
            .filter_map(|(step, key)| match step {
                AccessStep::MapKey => Some((key?, walked.map.as_ref())),
                AccessStep::Field(..) | AccessStep::Index => Some((key?, None)),
            })
            .map(|(key, map)| self.type_key(context, key, map))
            .collect()
    }

    fn type_key<C: AssociationTyping>(
        &self,
        context: &mut C,
        key: &Expr,
        map: Option<&Collection>,
    ) -> Result<TypedExpr, Diagnostic> {
        let key = context.type_child(key)?;
        let expected = map.map_or(&Collection::INDEX, Collection::key);
        context.fit(Expectation::plain(expected), &key.ty, key.span)?;
        if let Some(map) = map {
            context.require_map_key(map, key.span);
        }
        Ok(key)
    }
}

impl<C: AssociationTyping> ExpressionForm<C> for Association<'_> {
    fn type_against(
        &self,
        context: &mut C,
        _hint: Option<Expectation>,
    ) -> Result<TypedExpr, Diagnostic> {
        let value = context.type_child(&self.path.value)?;
        let value = context.moved_base(value);
        let base = PlaceType {
            ty: value.ty.clone(),
            span: value.span,
        };
        let walked = context.walk_path(&self.path.steps, base)?;
        let keys = self.type_keys(context, &walked)?;
        let item = context.type_child(&self.path.item)?;
        context.fit(Expectation::plain(&walked.item), &item.ty, item.span)?;
        let ty = context.resolve(&value.ty);
        let path = TypedPath {
            access: walked.access,
            keys,
        };
        Ok(TypedExpr {
            kind: TypedExprKind::Assoc(Box::new(value), Box::new(path), Box::new(item)),
            ty,
            span: self.span,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::Association;
    use crate::core::{Expr, ExprKind, KeyedPath, Leaf, Literal, PathStep};
    use crate::diagnostic::Diagnostic;
    use crate::source::Span;
    use crate::types::collection::Collection;
    use crate::types::expectation::Expectation;
    use crate::types::fields::{AccessPath, AccessStep};
    use crate::types::forms::collection_fixtures::CollectionFixtures;
    use crate::types::forms::form_fixtures::FormFixtures;
    use crate::types::forms::{
        ChildTyping, ExpressionForm, FieldMoves, MapKeys, PathWalks, PlaceType, TypeFitting,
        UnknownResolution, WalkedPath,
    };
    use crate::types::ty::Type;
    use crate::types::typed::TypedExpr;

    struct AssociationFixture {
        base: Type,
        collections: CollectionFixtures,
        fitted: Vec<Type>,
        required_keys: usize,
        moved: bool,
    }

    impl AssociationFixture {
        fn of(base: Type) -> Self {
            Self {
                base,
                collections: CollectionFixtures::new(),
                fitted: Vec::new(),
                required_keys: 0,
                moved: false,
            }
        }

        fn associate(&mut self, keys: usize) -> Result<TypedExpr, Diagnostic> {
            let path = KeyedPath {
                value: Box::new(FormFixtures::leaf(Literal::String(Rc::from("base")))),
                ..FormFixtures::keyed_path(keys)
            };
            Association::new(&path, FormFixtures::span()).type_against(self, None)
        }
    }

    impl ChildTyping for AssociationFixture {
        fn type_child(&mut self, child: &Expr) -> Result<TypedExpr, Diagnostic> {
            let ty = match child.kind() {
                ExprKind::Leaf(Leaf::Literal(Literal::String(_))) => self.base.clone(),
                _ => Type::bool(),
            };
            Ok(FormFixtures::typed_leaf(Literal::Bool(true), ty))
        }
    }

    impl TypeFitting for AssociationFixture {
        fn fit(
            &mut self,
            expectation: Expectation,
            _found: &Type,
            _span: Span,
        ) -> Result<(), Diagnostic> {
            self.fitted.push(expectation.expected.clone());
            Ok(())
        }
    }

    impl UnknownResolution for AssociationFixture {
        fn resolve(&self, value: &Type) -> Type {
            value.clone()
        }
    }

    impl PathWalks for AssociationFixture {
        fn walk_path(
            &mut self,
            steps: &[PathStep],
            base: PlaceType,
        ) -> Result<WalkedPath, Diagnostic> {
            let collection = self.collections.collection(&base.ty);
            let item = collection.value().clone();
            let map = Some(collection).filter(Collection::is_map);
            let step = map
                .as_ref()
                .map_or(AccessStep::Index, |_| AccessStep::MapKey);
            Ok(WalkedPath {
                access: AccessPath::new(vec![step; steps.len()]),
                map,
                item,
            })
        }
    }

    impl MapKeys for AssociationFixture {
        fn require_map_key(&mut self, _map: &Collection, _span: Span) {
            self.required_keys += 1;
        }
    }

    impl FieldMoves for AssociationFixture {
        fn moved_base(&mut self, base: TypedExpr) -> TypedExpr {
            self.moved = true;
            base
        }
    }

    #[test]
    fn a_map_assoc_fits_its_key_and_item_to_the_map() {
        let mut fixture = AssociationFixture::of(CollectionFixtures::map());
        let _ = fixture.associate(1);
        assert_eq!(fixture.fitted, [CollectionFixtures::key(), Type::bool()]);
    }

    #[test]
    fn a_map_assoc_requires_its_key_bounds() {
        let mut fixture = AssociationFixture::of(CollectionFixtures::map());
        let _ = fixture.associate(1);
        assert_eq!(fixture.required_keys, 1);
    }

    #[test]
    fn a_map_assoc_has_the_map_type() {
        let typed = AssociationFixture::of(CollectionFixtures::map()).associate(1);
        assert_eq!(
            typed.ok().map(|typed| typed.ty),
            Some(CollectionFixtures::map())
        );
    }

    #[test]
    fn an_assoc_reads_its_base_as_a_moved_field() {
        let mut fixture = AssociationFixture::of(CollectionFixtures::vector_of(Type::bool()));
        let _ = fixture.associate(1);
        assert!(fixture.moved);
    }

    #[test]
    fn a_vector_assoc_fits_each_key_to_an_index() {
        let mut fixture = AssociationFixture::of(CollectionFixtures::vector_of(Type::bool()));
        let _ = fixture.associate(2);
        assert_eq!(fixture.fitted[..2], [Collection::INDEX, Collection::INDEX]);
    }

    #[test]
    fn a_vector_assoc_fits_its_item_to_the_element() {
        let mut fixture = AssociationFixture::of(CollectionFixtures::vector_of(Type::bool()));
        let _ = fixture.associate(1);
        assert_eq!(fixture.fitted.last(), Some(&Type::bool()));
    }

    #[test]
    fn a_vector_assoc_has_its_base_type() {
        let typed =
            AssociationFixture::of(CollectionFixtures::vector_of(Type::bool())).associate(1);
        assert_eq!(
            typed.ok().map(|typed| typed.ty),
            Some(CollectionFixtures::vector_of(Type::bool()))
        );
    }
}
