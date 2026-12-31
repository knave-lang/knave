use std::rc::Rc;

use crate::core::{Declaration, Keyword, QualifiedName};
use crate::reader::Form;
use crate::scope::Scope;

pub(in crate::expand) struct DeclaredName {
    name: Form,
    declaration: Declaration,
    introduction: Scope,
}

impl DeclaredName {
    pub(in crate::expand) fn new(
        name: Form,
        declaration: Declaration,
        introduction: Scope,
    ) -> Self {
        Self {
            name,
            declaration,
            introduction,
        }
    }

    pub(in crate::expand) fn declaration(&self) -> Declaration {
        self.declaration
    }

    pub(in crate::expand) fn name(&self) -> Option<&str> {
        let name = self.name.as_symbol()?.name();
        Keyword::field_name(name).is_none().then_some(name)
    }

    pub(in crate::expand) fn is_type(&self) -> bool {
        self.declaration == Declaration::Type
    }

    pub(in crate::expand) fn case(&self) -> Option<Rc<str>> {
        let case = QualifiedName::new(self.name()?).last_segment()?;
        (self.declaration == Declaration::Value).then(|| case.into())
    }

    pub(in crate::expand) fn binder(&self) -> Form {
        let mut binder = self.name.clone();
        binder.flip_scope(self.introduction);
        binder
    }
}

#[cfg(test)]
mod tests {
    use super::DeclaredName;
    use crate::core::Declaration;
    use crate::reader::{Form, FormKind, Symbol};
    use crate::scope::{Scope, ScopeKind, ScopeSet, Scopes};
    use crate::source::{SourceId, Span};

    struct DeclaredFixture {
        introduction: Scope,
    }

    impl DeclaredFixture {
        fn new() -> Self {
            Self {
                introduction: Scopes::default().fresh(ScopeKind::Introduction),
            }
        }

        fn name(&self, scopes: &[Scope]) -> Form {
            let mut set = ScopeSet::default();
            scopes.iter().for_each(|scope| set.add(*scope));
            let symbol = Symbol::with_scopes("area", set);
            Form::new(FormKind::Symbol(symbol), Span::new(SourceId::new(0), 0..4))
        }

        fn binder_carries_the_introduction(&self, name: Form) -> bool {
            let binder = DeclaredName::new(name, Declaration::Value, self.introduction).binder();
            let symbol = binder.as_symbol().expect("the binder is a name");
            symbol.scopes().contains(self.introduction)
        }
    }

    #[test]
    fn a_name_the_call_was_given_loses_the_introduction() {
        let fixture = DeclaredFixture::new();
        let given = fixture.name(&[fixture.introduction]);
        assert!(!fixture.binder_carries_the_introduction(given));
    }

    #[test]
    fn a_name_the_macro_wrote_gains_the_introduction() {
        let fixture = DeclaredFixture::new();
        let written = fixture.name(&[]);
        assert!(fixture.binder_carries_the_introduction(written));
    }
}
