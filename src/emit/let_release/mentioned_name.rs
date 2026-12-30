use knave_expand::mangle::NameMangler;

use crate::core::BindingId;
use crate::types::{TypedBinder, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

pub(super) struct MentionedName {
    binding: BindingId,
    rust_name: String,
}

impl MentionedName {
    const UNREADABLE: &'static str = "_";

    pub(super) fn of(binder: &TypedBinder, program: &TypedProgram) -> Self {
        Self {
            binding: binder.binding,
            rust_name: NameMangler::local(program.bindings.get(binder.binding).name()),
        }
    }

    pub(super) fn appears_in(&self, expr: &TypedExpr) -> bool {
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => *local == self.binding,
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => {
                self.is_written_in(&template.template)
            }
            _ => (expr.children().into_iter()).any(|child| self.appears_in(child)),
        }
    }

    fn is_written_in(&self, rust: &str) -> bool {
        self.rust_name != Self::UNREADABLE
            && rust
                .split(|character: char| !character.is_alphanumeric() && character != '_')
                .any(|word| word == self.rust_name)
    }
}

#[cfg(test)]
mod tests {
    use super::MentionedName;
    use crate::typed_fixtures::TypedProgramFixture;
    use crate::types::{TypedBinder, TypedBodyItem, TypedExpr, TypedExprKind};

    struct MentionFixture;

    impl MentionFixture {
        fn is_mentioned(name: &str, body: &str) -> bool {
            let source = format!("(defn main () (local other 2) (local {name} 1) {body} (do))");
            let fixture = TypedProgramFixture::new(&source);
            let definition = fixture.definition_value("main");
            MentionedName::of(Self::last_binder(definition), fixture.program())
                .appears_in(definition)
        }

        fn last_binder(definition: &TypedExpr) -> &TypedBinder {
            let TypedExprKind::Fn(lambda) = &definition.kind else {
                panic!("the definition is a function");
            };
            let mut binders = lambda.body.items.iter().filter_map(|item| match item {
                TypedBodyItem::Let(binder, _) => Some(binder),
                TypedBodyItem::Expr(_) => None,
            });
            binders.next_back().expect("the function binds a local")
        }
    }

    #[test]
    fn a_name_that_code_reads_is_mentioned() {
        assert!(MentionFixture::is_mentioned("kept", "(println kept)"));
        assert!(!MentionFixture::is_mentioned("kept", "(println other)"));
    }

    #[test]
    fn a_name_that_rust_text_writes_is_mentioned() {
        assert!(MentionFixture::is_mentioned(
            "my-lock",
            "(println (rust \"my_lock + 1\" i64))"
        ));
        assert!(!MentionFixture::is_mentioned(
            "lock",
            "(println (rust \"i64::from(true) /* my_lock */\" i64))"
        ));
    }

    #[test]
    fn an_underscore_in_rust_text_mentions_no_name() {
        assert!(!MentionFixture::is_mentioned(
            "_",
            "(println (rust \"Some(1).map_or(0, |_| 1)\" i64))"
        ));
    }
}
