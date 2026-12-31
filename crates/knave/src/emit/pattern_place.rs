use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::Type;

#[derive(Clone, Copy)]
pub struct PatternPlace<'t> {
    ty: &'t Type,
    holder: Holder,
    guard_box: GuardBox,
    binding_mode: BindingMode,
}

pub struct HiddenName<'n> {
    name: &'n str,
    holder: Holder,
    guard_box: GuardBox,
}

pub struct CopiedName<'n> {
    name: &'n str,
    ty: &'n Type,
    binding_mode: BindingMode,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BindingMode {
    Move,
    WrittenRef,
    InheritedRef,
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
            binding_mode: BindingMode::Move,
        }
    }

    pub fn opened(self, destroyed: &FxHashSet<BindingId>) -> Self {
        let has_destructor = (self.named_type()).is_some_and(|(head, _)| destroyed.contains(&head));
        match self.holder {
            Holder::Owned if has_destructor => Self {
                holder: Holder::WithDestructor,
                binding_mode: BindingMode::WrittenRef,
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
            binding_mode: self.binding_mode.through(self.ty),
        }
    }

    pub fn in_guard(self) -> Self {
        Self {
            guard_box: GuardBox::Nested,
            binding_mode: BindingMode::InheritedRef,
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

    pub fn copied<'n>(&self, name: &'n str) -> CopiedName<'n>
    where
        't: 'n,
    {
        CopiedName {
            name,
            ty: self.ty,
            binding_mode: self.binding_mode,
        }
    }
}

impl CopiedName<'_> {
    pub fn binding(&self) -> String {
        match self.binding_mode {
            BindingMode::Move => format!("{}{}", Self::written_layers(self.ty), self.name),
            BindingMode::WrittenRef => format!("ref {}", self.name),
            BindingMode::InheritedRef => self.name.to_string(),
        }
    }

    pub fn value(&self) -> String {
        match self.binding_mode {
            BindingMode::Move => self.name.to_string(),
            BindingMode::WrittenRef | BindingMode::InheritedRef => {
                let layers = 1 + self.ty.depth_of_references_and_muts();
                format!("{}{}", "*".repeat(layers), self.name)
            }
        }
    }

    fn written_layers(ty: &Type) -> String {
        match ty {
            Type::Ref(_, inner) => format!("&{}", Self::written_layers(inner)),
            Type::Mut(_, inner) => format!("&mut {}", Self::written_layers(inner)),
            _ => String::new(),
        }
    }
}

impl BindingMode {
    fn through(self, holder: &Type) -> Self {
        if holder.is_reference() {
            Self::InheritedRef
        } else {
            self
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
