use super::ImplSelection;
use crate::types::typed::{TypedExpr, TypedExprKind, TypedLeaf};

pub struct FunctionSelection;

impl FunctionSelection {
    pub fn of(function: &TypedExpr) -> Option<ImplSelection> {
        match &function.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(_, selected)) => *selected,
            TypedExprKind::Fn(lambda) => lambda
                .wrapped_call()
                .and_then(|(wrapped, _)| Self::of(wrapped)),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{FunctionSelection, ImplSelection};
    use crate::types::typed_program_fixture::TypedProgramFixture;

    #[test]
    fn a_wrapped_method_keeps_the_impl_that_the_method_selects() {
        let typed = TypedProgramFixture::new(
            "(use kernel trait)
             (trait weighed (weight (fn (self) int)))
             (impl weighed int (weight (n) n))
             (type weigh-each (fn ((fn ((ref int)) int)) int))
             (defn weigh-each (weigh) (weigh 1))
             (defn main ()
               (local total (weigh-each weight))
               (println total))",
        );
        let call = typed.last_let_value("main").children();
        let wrapper = call.last().expect("the call passes the method");
        assert!(wrapper.lambda_value().is_some());
        assert!(matches!(
            FunctionSelection::of(wrapper),
            Some(ImplSelection::Written(_))
        ));
    }

    #[test]
    fn a_literal_selects_no_impl() {
        let typed = TypedProgramFixture::new("(defn main () (local one 1) (println one))");
        assert_eq!(FunctionSelection::of(typed.last_let_value("main")), None);
    }
}
