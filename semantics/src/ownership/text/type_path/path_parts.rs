use super::TypePath;
use crate::types::Type;

#[derive(Clone, Copy)]
pub struct PathParts<'p>(&'p [usize]);

impl<'p> PathParts<'p> {
    pub fn of(path: &'p TypePath) -> Self {
        Self(&path.0)
    }

    pub fn after(self, outer: &TypePath) -> Option<TypePath> {
        (self.0.strip_prefix(outer.0.as_slice())).map(|inner| TypePath(inner.to_vec()))
    }

    pub fn are_one_step(self) -> bool {
        self.0.len() == 1
    }

    pub fn start_in_a_result(self) -> bool {
        self.0.first() == Some(&TypePath::RESULT)
    }

    pub fn reach(self, ty: &Type) -> Option<&Type> {
        let Some((first, rest)) = self.0.split_first() else {
            return Some(ty);
        };
        let part = match ty {
            Type::Ref(_, inner) | Type::Mut(_, inner) => return self.reach(inner),
            Type::Function(_, _, result) if *first == TypePath::RESULT => result,
            Type::Named(_, parts) | Type::Function(_, parts, _) => parts.get(*first)?,
            _ => return None,
        };
        PathParts(rest).reach(part)
    }
}
