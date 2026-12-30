use rustc_hash::FxHashMap;

use crate::core::{BindingId, FieldLabel, FieldSpelling, ReferenceKind};
use crate::types::access::SchemeAccess;
use crate::types::expectation::SharedLayers;
use crate::types::forms::{DeclaredFieldReads, UnknownResolution};
use crate::types::owners::BuiltParts;
use crate::types::ty::Type;
use crate::types::typed::{
    TypedArgument, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedStructExpr,
};

pub(super) struct CopiedResult<'e, C> {
    context: C,
    lambda: &'e TypedLambda,
    bound: FxHashMap<BindingId, &'e TypedExpr>,
    copied_by_stored: FxHashMap<*const TypedExpr, Option<Type>>,
}

impl<'e, C: DeclaredFieldReads + SchemeAccess + UnknownResolution> CopiedResult<'e, C> {
    pub(super) fn new(context: C, lambda: &'e TypedLambda) -> Self {
        let bound = (lambda.body.let_bindings())
            .map(|(binder, value)| (binder.binding, value))
            .collect();
        Self {
            context,
            lambda,
            bound,
            copied_by_stored: FxHashMap::default(),
        }
    }

    pub(super) fn stored_reference(mut self) -> Option<Type> {
        self.copied_by(self.lambda.body.tail()?)
    }

    fn copied_by(&mut self, value: &'e TypedExpr) -> Option<Type> {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => {
                self.copied_by_a_stored(self.bound.get(binding)?)
            }
            TypedExprKind::Control(control) => self.copied_by_each(&control.results()),
            TypedExprKind::Borrow(ReferenceKind::Shared, lent) => self.held_by_a_local(lent),
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => (self
                .part_built_into(owner, label))
            .and_then(|part| self.copied_by_a_stored(part))
            .or_else(|| self.stored(owner, label)),
            _ => None,
        }
        .filter(|copied| SharedLayers::of(&self.context.resolve(&value.ty)).cover(copied))
    }

    fn copied_by_a_stored(&mut self, value: &'e TypedExpr) -> Option<Type> {
        if let Some(known) = self.copied_by_stored.get(&std::ptr::from_ref(value)) {
            return known.clone();
        }
        let copied = self.copied_by(value);
        (self.copied_by_stored).insert(value, copied.clone());
        copied
    }

    fn held_by_a_local(&self, lent: &TypedExpr) -> Option<Type> {
        matches!(lent.kind, TypedExprKind::Leaf(TypedLeaf::Local(_)))
            .then(|| self.context.resolve(&lent.ty))
            .filter(|held| matches!(held, Type::Ref(..)))
    }

    fn part_built_into(&self, owner: &'e TypedExpr, label: &FieldLabel) -> Option<&'e TypedExpr> {
        match &self.built_value(owner)?.kind {
            TypedExprKind::Struct(TypedStructExpr::New(_, fields)) => (fields.iter())
                .find_map(|(field, value)| (field.name == label.name).then_some(value)),
            TypedExprKind::Call(callee, arguments) => self.half_given_to(callee, arguments, label),
            _ => None,
        }
    }

    fn built_value(&self, value: &'e TypedExpr) -> Option<&'e TypedExpr> {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => {
                self.built_value(self.bound.get(binding)?)
            }
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                self.built_value(self.part_built_into(owner, label)?)
            }
            _ => Some(value),
        }
    }

    fn half_given_to(
        &self,
        callee: &TypedExpr,
        arguments: &'e [TypedArgument],
        label: &FieldLabel,
    ) -> Option<&'e TypedExpr> {
        let (TypedExprKind::Leaf(TypedLeaf::Global(function, _)), FieldSpelling::Pair(half)) =
            (&callee.kind, label.spelling)
        else {
            return None;
        };
        let scheme = self.context.schemes().schemes.scheme(*function)?;
        let argument = BuiltParts::argument_built_into(&scheme.body, half.index())?;
        Some(&arguments.get(argument)?.value)
    }

    fn copied_by_each(&mut self, results: &[&'e TypedExpr]) -> Option<Type> {
        let (first, others) = results.split_first()?;
        let copied = self.copied_by(first)?;
        (others.iter())
            .all(|other| self.copied_by(other).as_ref() == Some(&copied))
            .then_some(copied)
    }

    fn stored(&self, owner: &TypedExpr, label: &FieldLabel) -> Option<Type> {
        let owner = self.context.resolve(&owner.ty);
        let Type::Named(structure, arguments) = owner.referent() else {
            return None;
        };
        let read = (self.context).declared_read(*structure, &label.name, arguments)?;
        Some(self.context.resolve(&read.read)).filter(|stored| matches!(stored, Type::Ref(..)))
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::{CopiedResult, DeclaredFieldReads, SchemeAccess, UnknownResolution};
    use crate::core::BindingId;
    use crate::typed_fixtures::TypedProgramFixture;
    use crate::types::explanation_sources::ExplanationSources;
    use crate::types::fields::FieldRead;
    use crate::types::global_types::GlobalTypes;
    use crate::types::instantiation::Instantiation;
    use crate::types::obligations::{ObligationPass, ObligationSolver};
    use crate::types::scheme_environment::SchemeEnvironment;
    use crate::types::ty::Type;

    #[derive(Default)]
    struct CountedReads {
        resolved: Cell<usize>,
    }

    impl CountedReads {
        fn for_names_that_each_branch(names: usize) -> usize {
            Self::for_steps((1..=names).map(|name| {
                let before = name - 1;
                format!("y{name} (if (> c {name}) y{before} y{before})")
            }))
        }

        fn for_structs_that_each_branch(structs: usize) -> usize {
            Self::for_steps((1..=structs).map(|name| {
                let before = format!("(:left s{})", name - 1);
                format!(
                    "s{name} (->sides :left (if (> c {name}) {before} {before}) :right 1)
                     y{name} (:left s{name})"
                )
            }))
        }

        fn for_steps(steps: impl Iterator<Item = String>) -> usize {
            let steps: Vec<String> = steps.collect();
            let source = format!(
                "(defstruct (sides left right) :left left :right right)
                 (defn chosen ((name (ref string)) (c int))
                   (let (s0 (->sides :left (ref name) :right 1) y0 (ref name) {}) y{}))
                 (defn main () (println (chosen (ref (str \"a\")) 1)))",
                steps.join(" "),
                steps.len()
            );
            let program = TypedProgramFixture::new(&source);
            let reads = Self::default();
            let _ = CopiedResult::new(&reads, program.lambda("chosen")).stored_reference();
            reads.resolved.get()
        }
    }

    impl UnknownResolution for &CountedReads {
        fn resolve(&self, value: &Type) -> Type {
            self.resolved.set(self.resolved.get() + 1);
            value.clone()
        }
    }

    impl DeclaredFieldReads for &CountedReads {
        fn declared_read(&self, _: BindingId, _: &str, _: &[Type]) -> Option<FieldRead> {
            None
        }
    }

    impl SchemeAccess for &CountedReads {
        fn schemes(&self) -> &SchemeEnvironment {
            unreachable!("the fixture reads no half of a pair")
        }

        fn instantiation(&mut self) -> Instantiation<'_> {
            unreachable!("the fixture instantiates no scheme")
        }

        fn global_types(&mut self) -> GlobalTypes<'_> {
            unreachable!("the fixture types no global")
        }

        fn obligation_solver(&mut self, _: ObligationPass) -> ObligationSolver<'_> {
            unreachable!("the fixture solves no obligation")
        }

        fn explanation_sources(&self) -> ExplanationSources<'_> {
            unreachable!("the fixture explains no problem")
        }
    }

    #[test]
    fn a_name_that_each_branch_reads_is_followed_once() {
        let counts = [2, 4, 6].map(CountedReads::for_names_that_each_branch);
        assert_eq!(counts[2] - counts[1], counts[1] - counts[0]);
    }

    #[test]
    fn a_field_that_each_branch_reads_is_followed_once() {
        let counts = [2, 4, 6].map(CountedReads::for_structs_that_each_branch);
        assert_eq!(counts[2] - counts[1], counts[1] - counts[0]);
    }
}
