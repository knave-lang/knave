use rustc_hash::FxHashSet;

use crate::core::{BindingId, PrimitiveType};
use crate::types::{Type, TypedExpr, TypedExprKind, TypedLeaf};

pub struct ViewedValues<'v> {
    parameters: &'v FxHashSet<BindingId>,
}

impl<'v> ViewedValues<'v> {
    pub fn new(parameters: &'v FxHashSet<BindingId>) -> Self {
        Self { parameters }
    }

    pub fn reads(&self, value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.parameters.contains(binding),
            TypedExprKind::Call(..) | TypedExprKind::Variant(..) => Self::is_a_view(&value.ty),
            TypedExprKind::Control(control) => {
                control.tails().into_iter().any(|tail| self.reads(tail))
            }
            _ => false,
        }
    }

    fn is_a_view(ty: &Type) -> bool {
        match ty {
            Type::Ref(_, inner) => Self::is_a_view(inner),
            Type::Named(_, arguments) => {
                matches!(arguments.as_slice(), [held] if held.without_written_lifetimes() == Type::str_ref())
            }
            text => *text == Type::Primitive(PrimitiveType::Str),
        }
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashSet;

    use super::ViewedValues;
    use crate::typed_fixtures::TypedProgramFixture;

    struct LastLocal;

    impl LastLocal {
        fn reads_a_view(value: &str) -> bool {
            let source = format!("(defn main () (local kept {value}) (println 1))");
            let fixture = TypedProgramFixture::new(&source);
            ViewedValues::new(&FxHashSet::default()).reads(fixture.last_let_value("main"))
        }
    }

    #[test]
    fn a_case_that_holds_a_view_reads_as_a_view() {
        assert!(LastLocal::reads_a_view("(some \"a\")"));
        assert!(!LastLocal::reads_a_view("(some 1)"));
    }
}
