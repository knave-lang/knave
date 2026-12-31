use crate::types::ty::{Type, TypeVar};
use crate::types::typed::TypedProgram;

pub(in crate::types::stated_types) struct TypeHoles<'p> {
    program: &'p TypedProgram,
    filled: Vec<Option<Type>>,
}

impl<'p> TypeHoles<'p> {
    pub(in crate::types::stated_types) fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            filled: Vec::new(),
        }
    }

    pub(in crate::types::stated_types) fn hole(&mut self) -> Type {
        self.filled.push(None);
        Type::Var(TypeVar::new(self.filled.len() - 1))
    }

    pub(in crate::types::stated_types) fn opened(&mut self, ty: &Type) -> Type {
        if Self::may_be_a_number(ty) {
            return self.hole();
        }
        ty.map_parts(|part| self.opened(part))
    }

    fn may_be_a_number(ty: &Type) -> bool {
        match ty {
            Type::Primitive(primitive) => primitive.is_number(),
            Type::Generic(_) => true,
            _ => false,
        }
    }

    pub(in crate::types::stated_types) fn is_filled(&self, ty: &Type) -> bool {
        match self.bound(ty) {
            Type::Var(_) => false,
            bound => bound.parts().into_iter().all(|part| self.is_filled(part)),
        }
    }

    pub(in crate::types::stated_types) fn resolved(&self, ty: &Type) -> Type {
        self.bound(ty).map_parts(|part| self.resolved(part))
    }

    pub(in crate::types::stated_types) fn beneath_pointers(&self, ty: &Type) -> Type {
        self.resolved(self.pointed_to(ty))
    }

    fn bound<'t>(&'t self, ty: &'t Type) -> &'t Type {
        let mut bound = ty;
        while let Type::Var(hole) = bound
            && let Some(filled) = &self.filled[hole.index()]
        {
            bound = filled;
        }
        bound
    }

    fn pointed_to<'t>(&'t self, ty: &'t Type) -> &'t Type {
        match self.bound(ty) {
            Type::Ref(_, inner) | Type::Mut(_, inner) => self.pointed_to(inner),
            pointer @ Type::Named(_, content) if self.program.is_box(pointer) => {
                self.pointed_to(&content[0])
            }
            pointed => pointed,
        }
    }

    pub(in crate::types::stated_types) fn meet(&mut self, left: &Type, right: &Type) {
        match (left, right) {
            (Type::Primitive(_), Type::Primitive(_)) => {}
            (Type::Function(..), Type::Function(..)) => {
                self.meet_each(&left.parts(), &right.parts());
            }
            _ => self.meet_beneath_pointers(left, right),
        }
    }

    fn meet_beneath_pointers(&mut self, left: &Type, right: &Type) {
        match (self.pointed_to(left), self.pointed_to(right)) {
            (Type::Var(left), Type::Var(right)) => self.join(*left, *right),
            (Type::Var(hole), known) | (known, Type::Var(hole)) => {
                if !self.names_hole(known, *hole) {
                    self.fill(*hole, known.clone());
                }
            }
            (left @ Type::Named(..), right @ Type::Named(..))
            | (left @ Type::Function(..), right @ Type::Function(..)) => {
                let (left, right) = (left.clone(), right.clone());
                self.meet_each(&left.parts(), &right.parts());
            }
            _ => {}
        }
    }

    fn join(&mut self, left: TypeVar, right: TypeVar) {
        if left != right {
            self.fill(left.max(right), Type::Var(left.min(right)));
        }
    }

    fn fill(&mut self, hole: TypeVar, ty: Type) {
        self.filled[hole.index()] = Some(ty);
    }

    fn names_hole(&self, ty: &Type, hole: TypeVar) -> bool {
        match self.bound(ty) {
            Type::Var(named) => *named == hole,
            bound => (bound.parts().into_iter()).any(|part| self.names_hole(part, hole)),
        }
    }

    fn meet_each(&mut self, left: &[&Type], right: &[&Type]) {
        for (left, right) in left.iter().zip(right) {
            self.meet(left, right);
        }
    }
}
