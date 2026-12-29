use super::held_arguments::HeldArguments;
use super::held_closures::HeldClosures;
use crate::core::{BindingId, FieldLabel};
use crate::types::{AccessPath, AccessStep, DeclaredHolders, TypedExpr};

pub(super) struct AssociatedItem<'a> {
    holders: DeclaredHolders<'a>,
    held: HeldClosures,
}

impl<'a> AssociatedItem<'a> {
    pub(super) fn new(holders: DeclaredHolders<'a>, held: HeldClosures) -> Self {
        Self { holders, held }
    }

    pub(super) fn held_along(self, path: &AccessPath<TypedExpr>) -> HeldClosures {
        let holders = self.holders;
        (path.steps().iter().rev()).fold(self.held, |held, step| match step {
            AccessStep::Field(owner, label) => Self::in_field(holders, (*owner, label), &held),
            AccessStep::Index(_) => HeldClosures::Parts(vec![held]),
            AccessStep::MapKey(_) => HeldClosures::Parts(vec![HeldClosures::None, held]),
        })
    }

    fn in_field(
        holders: DeclaredHolders<'a>,
        (owner, label): (BindingId, &FieldLabel),
        held: &HeldClosures,
    ) -> HeldClosures {
        let Some(declared) = holders.field(owner, label) else {
            return HeldClosures::None;
        };
        let mut arguments = HeldArguments::default();
        for part in declared.types() {
            arguments.bind(part, held);
        }
        arguments.reaching(&declared.holder())
    }
}

#[cfg(test)]
mod tests {
    use super::AssociatedItem;
    use crate::emit::closure_hold::ClosureHold;
    use crate::emit::held_closures::HeldClosures;
    use crate::typed_fixtures::TypedProgramFixture;
    use crate::types::{DeclaredHolders, TypedExprKind};

    struct ItemFixture {
        source: TypedProgramFixture,
    }

    impl ItemFixture {
        fn with_path(path: &str) -> Self {
            let source = format!(
                "(defstruct (trip action)
                   :name str
                   :drives (vec action)
                   :spares (sorted-map str action))
                 (defn main ()
                   (local drive (fn () 1))
                   (local trips
                     (vec (->trip \"north\" (vec drive) (sorted-map \"a\" drive))))
                   (local changed (assoc-in trips {path} drive))
                   (println (len changed)))"
            );
            Self {
                source: TypedProgramFixture::new(&source),
            }
        }

        fn holds_the_item(&self) -> bool {
            let changed = self.source.last_let_value("main");
            let TypedExprKind::Assoc(_, path, _) = &changed.kind else {
                panic!("the last local holds the update");
            };
            let program = self.source.program();
            let holders = DeclaredHolders::new(program.declarations.types(), &program.bindings);
            let item = HeldClosures::Closure(ClosureHold::Settled);
            let trips = AssociatedItem::new(holders, item).held_along(path);
            matches!(
                trips.parts().first().map(HeldClosures::parts),
                Some([HeldClosures::Closure(ClosureHold::Settled)])
            )
        }
    }

    #[test]
    fn an_item_put_in_a_field_after_an_index_is_held_by_the_element() {
        for path in ["(0 :drives 0)", "(0 :spares \"b\")"] {
            assert!(ItemFixture::with_path(path).holds_the_item(), "{path}");
        }
    }
}
