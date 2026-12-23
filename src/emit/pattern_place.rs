use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::Type;

#[derive(Clone, Copy)]
pub struct PatternPlace<'t> {
    ty: &'t Type,
    holder: Holder,
    guard_box: GuardBox,
}

pub struct HiddenName<'n> {
    name: &'n str,
    holder: Holder,
    guard_box: GuardBox,
}

#[derive(Clone, Copy)]
enum Holder {
    Owned,
    WithDestructor,
    Shared,
    Mutable,
}

#[derive(Clone, Copy)]
enum GuardBox {
    Arm,
    Nested,
}

impl<'t> PatternPlace<'t> {
    pub fn of(ty: &'t Type) -> Self {
        Self {
            ty,
            holder: Holder::Owned.through(ty),
            guard_box: GuardBox::Arm,
        }
    }

    pub fn opened(self, destroyed: &FxHashSet<BindingId>) -> Self {
        let has_destructor = (self.named_type()).is_some_and(|(head, _)| destroyed.contains(&head));
        match self.holder {
            Holder::Owned if has_destructor => Self {
                holder: Holder::WithDestructor,
                ..self
            },
            _ => self,
        }
    }

    pub fn named_type(&self) -> Option<(BindingId, &'t [Type])> {
        let mut ty = self.ty;
        while ty.is_reference() {
            ty = ty.referent();
        }
        match ty {
            Type::Named(head, arguments) => Some((*head, arguments)),
            _ => None,
        }
    }

    pub fn part<'p>(&self, ty: &'p Type) -> PatternPlace<'p> {
        PatternPlace {
            ty,
            holder: self.holder.through(ty),
            guard_box: self.guard_box,
        }
    }

    pub fn in_guard(self) -> Self {
        Self {
            guard_box: GuardBox::Nested,
            ..self
        }
    }

    pub fn hidden<'n>(&self, name: &'n str) -> HiddenName<'n> {
        HiddenName {
            name,
            holder: self.holder,
            guard_box: self.guard_box,
        }
    }
}

impl HiddenName<'_> {
    pub fn binding(&self) -> String {
        match self.holder {
            Holder::WithDestructor => format!("ref {}", self.name),
            _ => self.name.to_string(),
        }
    }

    pub fn unboxed(&self) -> String {
        let name = self.name;
        match self.holder {
            Holder::Owned => format!("*{name}"),
            Holder::WithDestructor => format!("**{name}"),
            Holder::Shared => format!("&**{name}"),
            Holder::Mutable => format!("&mut **{name}"),
        }
    }

    pub fn tested_box(&self) -> String {
        match (self.guard_box, self.holder) {
            (GuardBox::Arm, Holder::Owned) => format!("&*{}", self.name),
            _ => format!("&**{}", self.name),
        }
    }
}

impl Holder {
    fn through(self, ty: &Type) -> Self {
        match (self, ty) {
            (Holder::Shared, _) | (_, Type::Ref(..)) => Holder::Shared,
            (_, Type::Mut(..)) => Holder::Mutable,
            _ => self,
        }
    }
}
