use super::value_part::{PartStep, ValuePart};
use crate::core::{BindingId, FieldLabel};
use crate::types::{DeclaredHolders, DeclaredParts, Type, TypedProgram};

pub(super) struct DeclaredPaths<'p> {
    holders: DeclaredHolders<'p>,
}

impl<'p> DeclaredPaths<'p> {
    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self {
            holders: DeclaredHolders::new(program.declarations.types(), &program.bindings),
        }
    }

    pub(super) fn behind(&self, ty: &Type, read: &ValuePart) -> Option<(Type, ValuePart)> {
        let ty = ty.referent().innermost_referent();
        let Type::Named(_, arguments) = ty else {
            return Some((ty.clone(), read.clone()));
        };
        match read.split_outermost() {
            None => Some((ty.clone(), read.clone())),
            Some((PartStep::Held(holder, position), inner)) => {
                let declared = self.declared_parts(*holder)?;
                let held = declared.types().get(*position)?;
                self.behind(&held.substitute(&declared.arguments(arguments)), &inner)
            }
            Some((PartStep::OfTypeArgument(position), inner)) => {
                self.behind(arguments.get(*position)?, &inner)
            }
        }
    }

    pub(super) fn read_in(&self, holder: BindingId, read: &ValuePart) -> Vec<(usize, ValuePart)> {
        let Some(declared) = self.declared_parts(holder) else {
            return Vec::new();
        };
        match read.split_outermost() {
            None => (0..declared.types().len())
                .map(|position| (position, ValuePart::default()))
                .collect(),
            Some((PartStep::Held(owner, position), inner)) if *owner == holder => {
                vec![(*position, inner)]
            }
            Some((PartStep::Held(..), _)) => Vec::new(),
            Some((PartStep::OfTypeArgument(argument), inner)) => {
                Self::declared_by_argument(&declared, *argument, &inner)
            }
        }
    }

    pub(super) fn pair_part(&self, pair: BindingId, label: &FieldLabel) -> Option<ValuePart> {
        let declared = self.holders.field(pair, label)?;
        let part = declared.types().first()?;
        ValuePart::each_declared_as(part, &declared.holder()).pop()
    }

    fn declared_by_argument(
        declared: &DeclaredParts<'_>,
        argument: usize,
        inner: &ValuePart,
    ) -> Vec<(usize, ValuePart)> {
        let holder = declared.holder();
        let Some(generic) = holder.parts().get(argument).copied() else {
            return Vec::new();
        };
        (declared.types().iter().enumerate())
            .flat_map(|(position, held)| {
                (ValuePart::each_declared_as(generic, held).into_iter())
                    .map(move |path| (position, path.of_part(inner)))
            })
            .collect()
    }

    fn declared_parts(&self, holder: BindingId) -> Option<DeclaredParts<'p>> {
        (self.holders.payloads(holder)).or_else(|| self.holders.fields(holder))
    }
}
