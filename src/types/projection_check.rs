use super::problems::{ProjectionNames, TypeProblems};
use super::projection::ProjectionTable;
use super::projection_facts::ProjectionFacts;
use super::ty::{GenericId, Type};
use super::written_projection::WrittenProjection;
use crate::core::BindingId;
use crate::diagnostic::{Diagnostic, Diagnostics};

#[derive(Default)]
pub(super) struct ProjectionCheck {
    written_projections: Vec<WrittenProjection>,
    checked_projections: usize,
}

impl ProjectionCheck {
    pub(super) fn record(&mut self, written: WrittenProjection) {
        self.written_projections.push(written);
    }

    pub(super) fn check_written_projections(&mut self, facts: &ProjectionFacts<'_>) -> Diagnostics {
        let unchecked = &self.written_projections[self.checked_projections..];
        let problems = unchecked
            .iter()
            .filter_map(|written| Self::check_written_projection(written, facts).err())
            .collect();
        self.checked_projections = self.written_projections.len();
        problems
    }

    pub(super) fn has_written_projection_on(
        &self,
        generic: GenericId,
        trait_binding: BindingId,
        projections: &ProjectionTable,
    ) -> bool {
        self.written_projections.iter().any(|written| {
            written.owner == Type::Generic(generic)
                && Self::projection_trait(written.projection, projections) == trait_binding
        })
    }

    fn check_written_projection(
        written: &WrittenProjection,
        facts: &ProjectionFacts<'_>,
    ) -> Result<(), Diagnostic> {
        let trait_binding = Self::projection_trait(written.projection, facts.projections);
        let names = ProjectionNames {
            projection: facts.bindings.get(written.projection).name(),
            trait_name: facts.bindings.get(trait_binding).name(),
            owner: &facts.display.show(&written.owner),
        };
        match &written.owner {
            Type::Generic(generic) if !Self::generic_implements(*generic, trait_binding, facts) => {
                Err(TypeProblems::projection_without_bound(&names, written.span))
            }
            _ if written.owner.is_unknown()
                || facts
                    .projections
                    .normalize_projection(written.projection, &written.owner)
                    .is_some() =>
            {
                Ok(())
            }
            _ => Err(TypeProblems::projection_without_implementor(
                &names,
                written.span,
            )),
        }
    }

    fn projection_trait(projection: BindingId, projections: &ProjectionTable) -> BindingId {
        projections
            .associated(projection)
            .expect("a written projection names a declared associated type")
            .trait_binding
    }

    fn generic_implements(
        generic: GenericId,
        trait_binding: BindingId,
        facts: &ProjectionFacts<'_>,
    ) -> bool {
        facts
            .unifier
            .generic_bounds(generic)
            .iter()
            .any(|bound| bound.binding == trait_binding)
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashMap;

    use super::ProjectionCheck;
    use crate::core::{BindingArena, BindingId, BindingInfo, BindingKind, ModuleId, PrimitiveType};
    use crate::source::{SourceId, Span};
    use crate::types::display::TypeDisplay;
    use crate::types::projection::{AssociatedType, ProjectionTable};
    use crate::types::projection_facts::ProjectionFacts;
    use crate::types::ty::{GenericId, GenericParam, Type};
    use crate::types::unifier::Unifier;
    use crate::types::written_projection::WrittenProjection;

    struct Tables {
        bindings: BindingArena,
        projections: ProjectionTable,
        unifier: Unifier,
        generics: FxHashMap<GenericId, GenericParam>,
    }

    impl Tables {
        fn facts(&self) -> ProjectionFacts<'_> {
            ProjectionFacts {
                bindings: &self.bindings,
                projections: &self.projections,
                unifier: &self.unifier,
                display: TypeDisplay::new(&self.bindings, &self.generics),
            }
        }
    }

    struct Fixture {
        tables: Tables,
        check: ProjectionCheck,
        projection: BindingId,
        shown: BindingId,
    }

    impl Fixture {
        fn new() -> Self {
            let mut bindings = BindingArena::default();
            let shown = bindings.add(BindingInfo::new(
                "shown".into(),
                BindingKind::Trait(ModuleId::new(0)),
                None,
            ));
            let projection = bindings.add(BindingInfo::new(
                "item".into(),
                BindingKind::AssociatedType,
                None,
            ));
            let mut projections = ProjectionTable::default();
            projections.declare(
                projection,
                AssociatedType {
                    trait_binding: shown,
                    parameter: "item".into(),
                    rust_name: "Item".into(),
                },
            );
            Self {
                tables: Tables {
                    bindings,
                    projections,
                    unifier: Unifier::default(),
                    generics: FxHashMap::default(),
                },
                check: ProjectionCheck::default(),
                projection,
                shown,
            }
        }

        fn write_on(&mut self, owner: Type) {
            self.check.record(WrittenProjection {
                projection: self.projection,
                owner,
                span: Span::new(SourceId::new(0), 0..0),
            });
        }

        fn problem_count(&mut self) -> usize {
            self.check
                .check_written_projections(&self.tables.facts())
                .len()
        }

        fn has_projection_of_shown_on(&self, generic: GenericId) -> bool {
            self.check
                .has_written_projection_on(generic, self.shown, &self.tables.projections)
        }

        fn integer() -> Type {
            Type::Primitive(PrimitiveType::I64)
        }
    }

    #[test]
    fn a_projection_without_an_implementor_is_reported_once() {
        let mut fixture = Fixture::new();
        fixture.write_on(Fixture::integer());
        assert_eq!(fixture.problem_count(), 1);
        assert_eq!(fixture.problem_count(), 0);
    }

    #[test]
    fn a_later_projection_is_checked_alone() {
        let mut fixture = Fixture::new();
        fixture.write_on(Fixture::integer());
        fixture.problem_count();
        fixture.write_on(Fixture::integer());
        assert_eq!(fixture.problem_count(), 1);
    }

    #[test]
    fn a_projection_on_a_generic_is_found_by_its_trait() {
        let mut fixture = Fixture::new();
        let generic = GenericId::new(0);
        fixture.write_on(Type::Generic(generic));
        assert!(fixture.has_projection_of_shown_on(generic));
        assert!(!fixture.has_projection_of_shown_on(GenericId::new(1)));
    }
}
