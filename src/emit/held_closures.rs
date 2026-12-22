use super::closure_hold::ClosureHold;
use super::type_parts::TypeParts;
use crate::types::Type;

#[derive(Clone)]
pub(super) struct HeldClosures {
    marked: Type,
}

impl HeldClosures {
    pub(super) fn all(ty: &Type, hold: ClosureHold) -> Self {
        let marked = match ty {
            Type::Function(..) => hold.marker(),
            _ => TypeParts::changed(ty, |part| Self::all(part, hold).marked),
        };
        Self { marked }
    }

    pub(super) fn in_parts_of(ty: &Type, marked: &Type) -> Self {
        Self::all(ty, ClosureHold::Unknown).joined(marked)
    }

    pub(super) fn joined(&self, other: &Type) -> Self {
        Self {
            marked: Self::join(&self.marked, other),
        }
    }

    pub(super) fn marked(&self) -> &Type {
        &self.marked
    }

    pub(super) fn moved_whole(self) -> Self {
        match self.marked {
            Type::Var(_) => self,
            _ => self.borrowed(),
        }
    }

    pub(super) fn borrowed(self) -> Self {
        self.each(ClosureHold::enclosed)
    }

    pub(super) fn taken_out(self) -> Self {
        match self.marked {
            Type::Var(_) => self.each(ClosureHold::taken_out),
            _ => self,
        }
    }

    pub(super) fn written_in(&self, ty: &Type) -> Type {
        Self::write(ty, &self.marked)
    }

    fn each(&self, change: fn(ClosureHold) -> ClosureHold) -> Self {
        Self {
            marked: Self::change(&self.marked, change),
        }
    }

    fn change(marked: &Type, change: fn(ClosureHold) -> ClosureHold) -> Type {
        match marked {
            Type::Var(marker) => change(ClosureHold::marked(*marker)).marker(),
            _ => TypeParts::changed(marked, |part| Self::change(part, change)),
        }
    }

    fn join(known: &Type, found: &Type) -> Type {
        match (known, found) {
            (Type::Var(known), Type::Var(found)) => ClosureHold::marked(*known)
                .max(ClosureHold::marked(*found))
                .marker(),
            (Type::Generic(_), _) => found.clone(),
            _ => TypeParts::changed_beside(known, found, Self::join),
        }
    }

    fn write(ty: &Type, marked: &Type) -> Type {
        match (ty, marked) {
            (Type::Function(..), Type::Var(marker))
                if !ClosureHold::marked(*marker).needs_written_type() =>
            {
                marked.clone()
            }
            _ => TypeParts::changed_beside(ty, marked, Self::write),
        }
    }
}
