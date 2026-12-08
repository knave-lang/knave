use super::fragment::{Code, Fragment};
use super::update_argument::UpdateArgument;
use crate::types::{TypedExpr, TypedExprKind, TypedLambda};

pub(super) enum UpdateFunction<'l> {
    Inlined(&'l TypedLambda),
    Called(UpdateArgument),
}

impl<'l> UpdateFunction<'l> {
    pub(super) fn inlinable(function: &'l TypedExpr) -> Option<&'l TypedLambda> {
        match &function.kind {
            TypedExprKind::Fn(lambda) if !lambda.body.contains_try() => Some(lambda),
            _ => None,
        }
    }

    fn argument(&self) -> Option<&UpdateArgument> {
        match self {
            Self::Inlined(_) => None,
            Self::Called(called) => Some(called),
        }
    }
}

pub(super) struct MapUpdateBlock<'l> {
    pub map_name: String,
    pub map: Code,
    pub key: UpdateArgument,
    pub function: UpdateFunction<'l>,
    pub default: UpdateArgument,
    pub removed_binding: String,
    pub updated: Code,
}

impl MapUpdateBlock<'_> {
    pub(super) fn code(&self) -> Code {
        let mut inner = self.map_binding();
        inner.extend(self.argument_bindings());
        inner.extend(self.removal());
        inner.extend(self.insertion());
        inner.push(Fragment::Newline);
        inner.push(Fragment::Text(self.map_name.clone()));
        Code::block(Fragment::braced(inner))
    }

    fn map_binding(&self) -> Vec<Fragment> {
        let mut binding = vec![
            Fragment::Newline,
            Fragment::Text(format!("let mut {} = ", self.map_name)),
        ];
        binding.extend(self.map.fragments.clone());
        binding.push(Fragment::Text(";".to_string()));
        binding
    }

    fn removal(&self) -> Vec<Fragment> {
        let mut removal = vec![
            Fragment::Newline,
            Fragment::Text(format!(
                "let {} = {}.remove(&",
                self.removed_binding, self.map_name
            )),
        ];
        removal.extend(self.key.usage().fragments);
        removal.push(Fragment::Text(").unwrap_or(".to_string()));
        removal.extend(self.default.usage().fragments);
        removal.push(Fragment::Text(");".to_string()));
        removal
    }

    fn insertion(&self) -> Vec<Fragment> {
        let mut insertion = vec![
            Fragment::Newline,
            Fragment::Text(format!("{}.insert(", self.map_name)),
        ];
        insertion.extend(self.key.usage().fragments);
        insertion.push(Fragment::Text(", ".to_string()));
        insertion.extend(self.updated.fragments.clone());
        insertion.push(Fragment::Text(");".to_string()));
        insertion
    }

    fn argument_bindings(&self) -> Vec<Fragment> {
        let arguments = [
            Some(&self.key),
            self.function.argument(),
            Some(&self.default),
        ];
        let mut bindings = Vec::new();
        for argument in arguments.into_iter().flatten() {
            if let Some(name) = &argument.name {
                bindings.push(Fragment::Newline);
                bindings.push(Fragment::Text(format!("let {name} = ")));
                bindings.extend(argument.code.fragments.clone());
                bindings.push(Fragment::Text(";".to_string()));
            }
        }
        bindings
    }
}
