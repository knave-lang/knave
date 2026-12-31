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

    pub(in crate::expand) fn name(&self) -> Option<&str> {
        let name = self.name.as_symbol()?.name();
        Keyword::field_name(name).is_none().then_some(name)
    }

    pub(in crate::expand) fn declaration(&self) -> Declaration {
        self.declaration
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
