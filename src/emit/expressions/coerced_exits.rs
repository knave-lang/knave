use rustc_hash::FxHashSet;

use crate::types::{Type, TypedExpr, TypedExprKind, TypedLeaf};

#[derive(Default)]
pub(in crate::emit) struct CoercedExits {
    dereferences: FxHashSet<*const TypedExpr>,
}

impl CoercedExits {
    pub(in crate::emit) fn of(definition: &TypedExpr) -> Self {
        let mut exits = Self::default();
        if let TypedExprKind::Fn(lambda) = &definition.kind
            && let Some(result) = lambda.body.tail()
            && matches!(result.ty, Type::Ref(..))
            && result.ty.is_concrete()
        {
            exits.leave_through(result);
        }
        exits
    }

    pub(in crate::emit) fn without_coercion<'e>(&self, value: &'e TypedExpr) -> &'e TypedExpr {
        match &value.kind {
            TypedExprKind::Deref(reference) if self.contain(value) => reference,
            _ => value,
        }
    }

    fn contain(&self, dereference: &TypedExpr) -> bool {
        self.dereferences.contains(&std::ptr::from_ref(dereference))
    }

    fn leave_through(&mut self, exit: &TypedExpr) {
        match &exit.kind {
            TypedExprKind::Control(control) => {
                for tail in control.tails() {
                    self.leave_through(tail);
                }
            }
            TypedExprKind::Deref(place) if Self::is_local(place) => {
                self.dereferences.insert(std::ptr::from_ref(exit));
            }
            _ => {}
        }
    }

    fn is_local(place: &TypedExpr) -> bool {
        matches!(place.kind, TypedExprKind::Leaf(TypedLeaf::Local(_)))
    }
}

#[cfg(test)]
mod tests {
    use super::CoercedExits;
    use crate::emit::test_program::TestProgram;
    use crate::types::{TypedExpr, TypedExprKind};

    struct ExitFixture {
        program: TestProgram,
    }

    impl ExitFixture {
        const SOURCE: &str = "
            (type direct (fn ((ref (ref str))) (ref str)))
            (defn direct (text) (deref text))
            (type chosen (fn ((ref (ref str)) bool) (ref str)))
            (defn chosen (text ready) (if ready (deref text) \"none\"))
            (type counted (fn ((ref int)) int))
            (defn counted (count) (deref count))
            (type kept (fn ((ref (ref str))) (option (ref str))))
            (defn kept (text) (some (deref text)))
            (type first-of (where (a) (fn ((ref (ref a))) (ref a))))
            (defn first-of (value) (deref value))
            (def number 7)
            (defn main ()
              (let (text \"a\" count 1)
                (prn (direct (ref text)) (chosen (ref text) true) (counted (ref count)))
                (prn (kept (ref text)) (first-of (ref text)) number)))";

        fn new() -> Self {
            Self {
                program: TestProgram::checked(Self::SOURCE),
            }
        }

        fn coerced(&self, definition: &str) -> usize {
            let value = self.program.definition_value(definition);
            let exits = CoercedExits::of(value);
            Self::dereferences(value)
                .into_iter()
                .filter(|dereference| {
                    !std::ptr::eq(exits.without_coercion(dereference), *dereference)
                })
                .count()
        }

        fn dereferences(value: &TypedExpr) -> Vec<&TypedExpr> {
            let mut open = vec![value];
            let mut found = Vec::new();
            while let Some(expr) = open.pop() {
                if matches!(expr.kind, TypedExprKind::Deref(_)) {
                    found.push(expr);
                }
                open.extend(expr.children());
            }
            found
        }
    }

    #[test]
    fn a_returned_reference_is_coerced() {
        assert_eq!(ExitFixture::new().coerced("direct"), 1);
    }

    #[test]
    fn a_reference_that_a_branch_returns_is_coerced() {
        assert_eq!(ExitFixture::new().coerced("chosen"), 1);
    }

    #[test]
    fn a_returned_value_keeps_its_dereference() {
        assert_eq!(ExitFixture::new().coerced("counted"), 0);
    }

    #[test]
    fn a_dereference_inside_a_returned_value_is_kept() {
        assert_eq!(ExitFixture::new().coerced("kept"), 0);
    }

    #[test]
    fn a_result_of_a_type_parameter_keeps_its_dereference() {
        assert_eq!(ExitFixture::new().coerced("first-of"), 0);
    }

    #[test]
    fn a_definition_of_a_value_has_no_exit() {
        assert_eq!(ExitFixture::new().coerced("number"), 0);
    }
}
