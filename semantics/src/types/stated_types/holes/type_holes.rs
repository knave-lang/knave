use crate::source::Span;
use crate::types::ty::Type;
use crate::types::typed::TypedProgram;
use crate::types::unifier::Unifier;

pub(in crate::types::stated_types) struct TypeHoles<'p> {
    program: &'p TypedProgram,
    unifier: Unifier,
    span: Span,
}

impl<'p> TypeHoles<'p> {
    pub(in crate::types::stated_types) fn new(program: &'p TypedProgram, span: Span) -> Self {
        Self {
            program,
            unifier: Unifier::default(),
            span,
        }
    }

    pub(in crate::types::stated_types) fn hole(&mut self) -> Type {
        self.unifier.fresh()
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
        !self.resolved(ty).has_vars()
    }

    pub(in crate::types::stated_types) fn resolved(&self, ty: &Type) -> Type {
        self.unifier.resolve(ty)
    }

    pub(in crate::types::stated_types) fn beneath_pointers(&self, ty: &Type) -> Type {
        let pointer = self.resolved(ty);
        match &pointer {
            Type::Ref(_, inner) | Type::Mut(_, inner) => self.beneath_pointers(inner),
            Type::Named(_, content) if self.program.is_box(&pointer) => {
                self.beneath_pointers(&content[0])
            }
            _ => pointer,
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
        let left = self.beneath_pointers(left);
        let right = self.beneath_pointers(right);
        match (&left, &right) {
            (Type::Var(_), _) | (_, Type::Var(_)) => self.fill(&left, &right),
            (Type::Named(..), Type::Named(..)) | (Type::Function(..), Type::Function(..)) => {
                self.meet_each(&left.parts(), &right.parts());
            }
            _ => {}
        }
    }

    fn fill(&mut self, left: &Type, right: &Type) {
        self.unifier.unify(left, right, self.span).ok();
    }

    fn meet_each(&mut self, left: &[&Type], right: &[&Type]) {
        for (left, right) in left.iter().zip(right) {
            self.meet(left, right);
        }
    }
}
