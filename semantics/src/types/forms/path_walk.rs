use super::place_type::PlaceType;
use super::walked_key::WalkedKey;
use super::walked_path::WalkedPath;
use super::{PathWalkTyping, PathWalks};
use crate::core::{Expr, FieldLabel, PathStep};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::collection::Collection;
use crate::types::collection_kind::CollectionKind;
use crate::types::expectation::Expectation;
use crate::types::fields::{AccessPath, AccessStep};
use crate::types::problems::PathProblems;
use crate::types::ty::Type;

struct PathWalk<'e> {
    rest: &'e [PathStep],
    access: Vec<AccessStep<WalkedKey<'e>>>,
}

impl<C: PathWalkTyping> PathWalks for C {
    fn walk_path<'e>(
        &mut self,
        steps: &'e [PathStep],
        base: PlaceType,
    ) -> Result<WalkedPath<'e>, Diagnostic> {
        PathWalk::along(steps).from(self, base)
    }
}

impl<'e> PathWalk<'e> {
    const ONE_VECTOR: usize = 1;

    fn along(steps: &'e [PathStep]) -> Self {
        Self {
            rest: steps,
            access: Vec::with_capacity(steps.len()),
        }
    }

    fn from<C: PathWalkTyping>(
        mut self,
        context: &mut C,
        base: PlaceType,
    ) -> Result<WalkedPath<'e>, Diagnostic> {
        let mut place = base;
        while let Some((step, later)) = self.rest.split_first() {
            self.rest = later;
            if !self.is_at_base() {
                place.ty = Self::behind_mut(context.resolve(&place.ty));
            }
            place = match step {
                PathStep::Field(label) => self.enter_field(context, label, &place)?,
                PathStep::Key(key) => self.enter_collection(context, key, &place)?,
            };
        }
        Ok(WalkedPath {
            access: AccessPath::new(self.access),
            item: place.ty,
        })
    }

    fn is_at_base(&self) -> bool {
        self.access.is_empty()
    }

    fn behind_mut(ty: Type) -> Type {
        match ty {
            Type::Mut(_, inner) => Self::behind_mut(*inner),
            _ => ty,
        }
    }

    fn enter_field<C: PathWalkTyping>(
        &mut self,
        context: &mut C,
        label: &FieldLabel,
        owner: &PlaceType,
    ) -> Result<PlaceType, Diagnostic> {
        let entered = if self.is_at_base() {
            context.enter_field_of_base(owner, label)?
        } else {
            context.enter_field(&owner.ty, label)?
        };
        self.access
            .push(AccessStep::Field(entered.owner, label.clone()));
        Ok(PlaceType {
            ty: entered.ty,
            span: label.span,
        })
    }

    fn enter_collection<C: PathWalkTyping>(
        &mut self,
        context: &mut C,
        key: &'e Expr,
        place: &PlaceType,
    ) -> Result<PlaceType, Diagnostic> {
        match context.collection_of(&context.resolve(&place.ty)) {
            Some(map) if map.is_map() => self.enter_map(key, map),
            _ => self.enter_vector(context, key, place),
        }
    }

    fn enter_map(&mut self, key: &'e Expr, map: Collection) -> Result<PlaceType, Diagnostic> {
        if let Some(step) = self.rest.first() {
            return Err(PathProblems::step_after_map_key(step.span(), key.span()));
        }
        let value = PlaceType {
            ty: map.value().clone(),
            span: key.span(),
        };
        self.access.push(AccessStep::MapKey(WalkedKey {
            written: key,
            map: Some(map),
        }));
        Ok(value)
    }

    fn enter_vector<C: PathWalkTyping>(
        &mut self,
        context: &mut C,
        key: &'e Expr,
        place: &PlaceType,
    ) -> Result<PlaceType, Diagnostic> {
        let element = context.fresh();
        let expected = Self::sequence_like(context, &place.ty, &element);
        let fitted = context.fit(Expectation::plain(&expected), &place.ty, place.span);
        fitted.map_err(|error| {
            let refused = if self.is_at_base() {
                error
            } else {
                Self::refused_element(context, &place.ty, key.span())
            };
            context.explain_struct_base(refused, &place.ty)
        })?;
        self.access.push(AccessStep::Index(WalkedKey {
            written: key,
            map: None,
        }));
        Ok(PlaceType {
            ty: element,
            span: key.span(),
        })
    }

    fn refused_element<C: PathWalkTyping>(
        context: &mut C,
        element: &Type,
        key: Span,
    ) -> Diagnostic {
        let shown = context.describe(element);
        match context.collection_of_referent(element) {
            Some(_) => PathProblems::borrowed_collection(&shown, key),
            None => PathProblems::no_collection(&shown, key),
        }
    }

    fn sequence_like<C: PathWalkTyping>(context: &C, place: &Type, element: &Type) -> Type {
        match context.collection_of(&context.resolve(place)) {
            Some(collection) if collection.kind() == CollectionKind::Slice => {
                context.slice_of(element.clone())
            }
            _ => context.nested_vector_of(Self::ONE_VECTOR, element),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{PlaceType, WalkedPath};
    use crate::core::{BindingId, FieldLabel, FieldSpelling, Literal, PathStep, WritingModule};
    use crate::diagnostic::Diagnostic;
    use crate::source::Span;
    use crate::types::collection::Collection;
    use crate::types::expectation::Expectation;
    use crate::types::fields::AccessStep;
    use crate::types::forms::collection_fixtures::CollectionFixtures;
    use crate::types::forms::form_fixtures::FormFixtures;
    use crate::types::forms::{
        CollectionLookups, EnteredField, FieldSteps, PathWalks, ReferentCollections, SliceShapes,
        StructBases, TypeDisplays, TypeFitting, UnknownResolution, Unknowns, VectorShapes,
    };
    use crate::types::problems::{PathProblems, TypeProblems};
    use crate::types::ty::Type;

    #[derive(Default)]
    struct WalkFixture {
        collections: CollectionFixtures,
        field: Option<Type>,
        element: Option<Type>,
        refuses_fits: bool,
        fitted: Vec<Type>,
        entered_base: Option<Type>,
        entered: Vec<Type>,
    }

    impl WalkFixture {
        fn with_field(field: Type) -> Self {
            Self {
                field: Some(field),
                ..Self::default()
            }
        }

        fn walk<'e>(
            &mut self,
            base: Type,
            steps: &'e [PathStep],
        ) -> Result<WalkedPath<'e>, Diagnostic> {
            let base = PlaceType {
                ty: base,
                span: FormFixtures::span(),
            };
            self.walk_path(steps, base)
        }

        fn refused_title(field: Type, steps: &[PathStep]) -> Option<String> {
            let mut fixture = Self {
                refuses_fits: true,
                ..Self::with_field(field)
            };
            let refused = fixture.walk(Type::bool(), steps).err();
            refused.map(|error| error.title().to_string())
        }

        fn refused_fit(span: Span) -> Diagnostic {
            TypeProblems::wrong_argument_count(1, 0, span)
        }

        fn entered_field(&self) -> EnteredField {
            EnteredField {
                owner: BindingId::from_index(0),
                ty: self.field.clone().expect("the fixture declares a field"),
            }
        }

        fn shape(walked: &WalkedPath) -> String {
            (walked.access.steps().iter())
                .map(|step| match step {
                    AccessStep::Field(..) => 'f',
                    AccessStep::Index(_) => 'i',
                    AccessStep::MapKey(_) => 'k',
                })
                .collect()
        }

        fn key() -> PathStep {
            PathStep::Key(FormFixtures::leaf(Literal::Bool(true)))
        }

        fn field_step() -> PathStep {
            PathStep::Field(FieldLabel {
                name: "make".into(),
                span: FormFixtures::span(),
                spelling: FieldSpelling::Keyword,
                written_in: WritingModule::default(),
            })
        }

        fn vector_of_maps() -> Type {
            CollectionFixtures::vector_of(CollectionFixtures::map())
        }
    }

    impl CollectionLookups for WalkFixture {
        fn collection_of(&self, ty: &Type) -> Option<Collection> {
            self.collections.collection_of(ty)
        }
    }

    impl FieldSteps for WalkFixture {
        fn enter_field_of_base(
            &mut self,
            base: &PlaceType,
            _label: &FieldLabel,
        ) -> Result<EnteredField, Diagnostic> {
            self.entered_base = Some(base.ty.clone());
            Ok(self.entered_field())
        }

        fn enter_field(
            &mut self,
            owner: &Type,
            _label: &FieldLabel,
        ) -> Result<EnteredField, Diagnostic> {
            self.entered.push(owner.clone());
            Ok(self.entered_field())
        }
    }

    impl ReferentCollections for WalkFixture {
        fn collection_of_referent(&self, ty: &Type) -> Option<Collection> {
            self.collections.collection_of_referent(ty)
        }
    }

    impl SliceShapes for WalkFixture {
        fn slice_of(&self, element: Type) -> Type {
            CollectionFixtures::slice_of(element)
        }
    }

    impl StructBases for WalkFixture {
        fn explain_struct_base(&self, error: Diagnostic, _base: &Type) -> Diagnostic {
            error.with_help(TypeProblems::struct_base_help())
        }
    }

    impl TypeDisplays for WalkFixture {
        fn describe(&mut self, _ty: &Type) -> String {
            "an element".to_string()
        }
    }

    impl TypeFitting for WalkFixture {
        fn fit(
            &mut self,
            expectation: Expectation,
            _found: &Type,
            span: Span,
        ) -> Result<(), Diagnostic> {
            self.fitted.push(expectation.expected.clone());
            if self.refuses_fits {
                return Err(Self::refused_fit(span));
            }
            Ok(())
        }
    }

    impl UnknownResolution for WalkFixture {
        fn resolve(&self, value: &Type) -> Type {
            match &self.element {
                Some(element) if *value == CollectionFixtures::element() => element.clone(),
                _ => value.clone(),
            }
        }
    }

    impl Unknowns for WalkFixture {
        fn fresh(&mut self) -> Type {
            CollectionFixtures::element()
        }
    }

    impl VectorShapes for WalkFixture {
        fn nested_vector_of(&self, depth: usize, element: &Type) -> Type {
            CollectionFixtures::nested_vector_of(depth, element)
        }
    }

    #[test]
    fn each_index_fits_its_place_to_a_vector() {
        let mut fixture = WalkFixture::default();
        let base = CollectionFixtures::vector_of(Type::bool());
        let steps = [WalkFixture::key(), WalkFixture::key()];
        let walked = fixture.walk(base, &steps);
        let vector = CollectionFixtures::vector_of(CollectionFixtures::element());
        assert_eq!(fixture.fitted, [vector.clone(), vector]);
        assert!(walked.is_ok_and(|walked| WalkFixture::shape(&walked) == "ii"));
    }

    #[test]
    fn an_index_into_a_slice_fits_its_place_to_a_slice() {
        let mut fixture = WalkFixture::default();
        let base = CollectionFixtures::slice_of(Type::bool());
        let _ = fixture.walk(base, &[WalkFixture::key()]);
        let expected = CollectionFixtures::slice_of(CollectionFixtures::element());
        assert_eq!(fixture.fitted, [expected]);
    }

    #[test]
    fn a_refused_base_explains_a_struct_base() {
        let mut fixture = WalkFixture {
            refuses_fits: true,
            ..WalkFixture::default()
        };
        let error = fixture.walk(Type::bool(), &[WalkFixture::key()]).err();
        assert!(error.is_some_and(|error| !error.helps().is_empty()));
    }

    #[test]
    fn a_refused_base_keeps_the_error_of_the_fit() {
        let title = WalkFixture::refused_title(Type::bool(), &[WalkFixture::key()]);
        let fit = WalkFixture::refused_fit(FormFixtures::span());
        assert_eq!(title.as_deref(), Some(fit.title()));
    }

    #[test]
    fn a_refused_step_after_the_base_says_what_the_key_enters() {
        let vector = CollectionFixtures::vector_of(Type::bool());
        let span = FormFixtures::span();
        for (field, refused) in [
            (Type::bool(), PathProblems::no_collection("", span)),
            (
                Type::shared(vector),
                PathProblems::borrowed_collection("", span),
            ),
        ] {
            let steps = [WalkFixture::field_step(), WalkFixture::key()];
            let title = WalkFixture::refused_title(field, &steps);
            assert_eq!(title.as_deref(), Some(refused.title()));
        }
    }

    #[test]
    fn a_key_of_a_map_leads_to_its_value() {
        let mut fixture = WalkFixture::default();
        let steps = [WalkFixture::key()];
        let walked = fixture.walk(CollectionFixtures::map(), &steps);
        assert!(walked.is_ok_and(|walked| {
            WalkFixture::shape(&walked) == "k"
                && walked.access.keys().all(|key| key.map.is_some())
                && walked.item == Type::bool()
        }));
    }

    #[test]
    fn a_map_key_follows_the_indexes_that_reach_its_map() {
        let mut fixture = WalkFixture {
            element: Some(CollectionFixtures::map()),
            ..WalkFixture::default()
        };
        let steps = [WalkFixture::key(), WalkFixture::key()];
        let walked = fixture.walk(WalkFixture::vector_of_maps(), &steps);
        assert!(walked.is_ok_and(|walked| WalkFixture::shape(&walked) == "ik"));
    }

    #[test]
    fn a_later_key_enters_the_collection_behind_a_mut() {
        for (inner, shape) in [
            (CollectionFixtures::map(), "ik"),
            (CollectionFixtures::vector_of(Type::bool()), "ii"),
        ] {
            let mut fixture = WalkFixture {
                element: Some(Type::mutable(Type::mutable(inner))),
                ..WalkFixture::default()
            };
            let steps = [WalkFixture::key(), WalkFixture::key()];
            let walked = fixture.walk(WalkFixture::vector_of_maps(), &steps);
            assert!(walked.is_ok_and(|walked| WalkFixture::shape(&walked) == shape));
        }
    }

    #[test]
    fn a_step_after_a_map_key_is_refused() {
        for later in [WalkFixture::key(), WalkFixture::field_step()] {
            let mut fixture = WalkFixture::default();
            let steps = [WalkFixture::key(), later];
            assert!(fixture.walk(CollectionFixtures::map(), &steps).is_err());
        }
    }

    #[test]
    fn a_field_step_leads_to_the_type_of_the_field() {
        let mut fixture = WalkFixture::with_field(CollectionFixtures::map());
        let steps = [WalkFixture::field_step(), WalkFixture::key()];
        let walked = fixture.walk(Type::bool(), &steps);
        assert!(walked.is_ok_and(|walked| WalkFixture::shape(&walked) == "fk"));
        assert_eq!(fixture.entered_base, Some(Type::bool()));
        assert!(fixture.entered.is_empty());
    }

    #[test]
    fn a_field_step_enters_a_mut_base_as_it_is() {
        let mut fixture = WalkFixture::with_field(Type::bool());
        let base = Type::mutable(Type::unit());
        let steps = [WalkFixture::field_step()];
        let walked = fixture.walk(base.clone(), &steps);
        assert!(walked.is_ok());
        assert_eq!(fixture.entered_base, Some(base));
    }

    #[test]
    fn a_later_step_enters_the_place_behind_a_mut() {
        let mut fixture = WalkFixture {
            element: Some(Type::mutable(Type::mutable(Type::unit()))),
            ..WalkFixture::with_field(Type::bool())
        };
        let steps = [WalkFixture::key(), WalkFixture::field_step()];
        let base = CollectionFixtures::vector_of(Type::bool());
        let walked = fixture.walk(base, &steps);
        assert!(walked.is_ok_and(|walked| WalkFixture::shape(&walked) == "if"));
        assert_eq!(fixture.entered, [Type::unit()]);
    }
}
