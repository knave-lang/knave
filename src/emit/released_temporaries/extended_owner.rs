use crate::emit::called_templates::CalledTemplates;
use crate::emit::owner_rules::OwnerRules;
use crate::emit::path_step::PathStep;
use crate::types::{TypedControl, TypedExpr, TypedExprKind, TypedLambda, TypedStructExpr};

#[derive(Clone, Copy)]
pub struct ExtendedOwner<'r, 'p> {
    rules: &'r OwnerRules<'p>,
}

impl<'r, 'p> ExtendedOwner<'r, 'p> {
    pub fn new(rules: &'r OwnerRules<'p>) -> Self {
        Self { rules }
    }

    pub fn is_in_a_called_closure(self, path: &[&TypedExpr]) -> bool {
        let builders = (path.windows(2).rev())
            .take_while(|step| self.extends(step))
            .count();
        let outermost = path.len() - builders;
        (path[..outermost].windows(2).last()).is_some_and(|step| {
            (PathStep::first_of(step).passed_argument())
                .is_some_and(|(call, _)| TypedLambda::inlinable_literal(call.callee).is_some())
        })
    }

    pub fn ends(self, path: &[&TypedExpr]) -> bool {
        let Some((temporary, outside)) = path.split_last() else {
            return false;
        };
        if Self::is_a_borrow(temporary) {
            return self.each_extends(path);
        }
        let values = if self.is_a_part(temporary) {
            path
        } else {
            outside
        };
        let part = self.outermost_part(values);
        part < values.len() && self.each_extends(&path[..=part])
    }

    fn outermost_part(self, values: &[&TypedExpr]) -> usize {
        (values.iter().enumerate().rev())
            .take_while(|(_, value)| self.is_a_part(value) || Self::is_a_borrow(value))
            .filter(|(_, value)| self.is_a_part(value))
            .last()
            .map_or(values.len(), |(part, _)| part)
    }

    fn is_a_borrow(value: &TypedExpr) -> bool {
        matches!(value.kind, TypedExprKind::Borrow(..))
    }

    fn each_extends(self, builders: &[&TypedExpr]) -> bool {
        builders.windows(2).all(|step| self.extends(step))
    }

    fn is_a_part(self, value: &TypedExpr) -> bool {
        matches!(
            value.kind,
            TypedExprKind::Struct(TypedStructExpr::Field(..))
        ) || self.templates().read_an_item(value)
    }

    fn extends(self, step: &[&TypedExpr]) -> bool {
        match &step[0].kind {
            TypedExprKind::Borrow(..)
            | TypedExprKind::Deref(_)
            | TypedExprKind::Variant(..)
            | TypedExprKind::Struct(TypedStructExpr::New(..)) => true,
            TypedExprKind::Control(TypedControl::Block(block)) => {
                block.tail().is_some_and(|tail| std::ptr::eq(tail, step[1]))
            }
            _ => self.templates().build_a_pair(PathStep::first_of(step)),
        }
    }

    fn templates(self) -> CalledTemplates<'p> {
        CalledTemplates::new(self.rules.program(), self.rules.plan())
    }
}

#[cfg(test)]
mod tests {
    use super::ExtendedOwner;
    use crate::emit::owner_rules::OwnerRules;
    use crate::emit::test_program::TestProgram;

    struct ExtensionFixture {
        program: TestProgram,
    }

    impl ExtensionFixture {
        const OWNER: &'static str = "(->counted :text \"a\" :sizes (vec 1 2))";
        const SOURCE: &'static str = "
            (defstruct counted :text (ref str) :sizes (vec int))
            (type same (where (a) (fn ((ref a)) (ref a))))
            (defn same (value) value)
            (defn copied-item ()
              (local x (deref (ref (at (:sizes (->counted :text \"a\" :sizes (vec 1 2))) 0)))) x)
            (defn copied-field ()
              (local x (deref (ref (ref (:text (->counted :text \"a\" :sizes (vec 1 2))))))) (len x))
            (defn copied-out-of-a-call ()
              (local x (deref (same (ref (at (:sizes (->counted :text \"a\" :sizes (vec 1 2))) 0))))) x)
            (defn main ())";

        fn extends_the_owner(function: &str) -> bool {
            let program = TestProgram::checked(Self::SOURCE);
            let fixture = Self { program };
            let plan = fixture.program.plan();
            let value = fixture.program.last_let_value(function);
            let rules = OwnerRules::new(fixture.program.program(), &plan, value);
            ExtendedOwner::new(&rules).ends(&fixture.program.path_to(value, Self::OWNER))
        }
    }

    #[test]
    fn a_copy_leaves_the_value_that_holds_its_part_in_place() {
        assert!(ExtensionFixture::extends_the_owner("copied-item"));
        assert!(ExtensionFixture::extends_the_owner("copied-field"));
    }

    #[test]
    fn a_call_between_the_copy_and_the_part_ends_the_extension() {
        assert!(!ExtensionFixture::extends_the_owner("copied-out-of-a-call"));
    }
}
