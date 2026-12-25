use super::fragment::{Code, Fragment};
use crate::types::{TypedExpr, TypedExprKind, TypedLeaf};

pub(super) struct UpdateArgument {
    name: Option<String>,
    code: Code,
}

impl UpdateArgument {
    pub(super) fn repeats(value: &TypedExpr) -> bool {
        matches!(
            value.kind,
            TypedExprKind::Leaf(TypedLeaf::Literal(_) | TypedLeaf::Local(_))
        )
    }

    pub(super) fn inline(code: Code) -> Self {
        Self { name: None, code }
    }

    pub(super) fn named(name: String, code: Code) -> Self {
        Self {
            name: Some(name),
            code,
        }
    }

    pub(super) fn into_named(self) -> Option<(String, Code)> {
        let name = self.name?;
        Some((name, self.code))
    }

    pub(super) fn binding(&self) -> Vec<Fragment> {
        let Some(name) = &self.name else {
            return Vec::new();
        };
        let mut binding = vec![Fragment::Newline, Fragment::Text(format!("let {name} = "))];
        binding.extend(self.code.fragments.clone());
        binding.push(Fragment::Text(";".to_string()));
        binding
    }

    pub(super) fn usage(&self) -> Code {
        match &self.name {
            Some(name) => Code::atom(name.clone()),
            None => self.code.clone(),
        }
    }

    pub(super) fn called_with(&self, argument: &str) -> Code {
        let mut call = self.usage();
        call.fragments.push(Fragment::Text(format!("({argument})")));
        call
    }
}
