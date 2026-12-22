use rustc_hash::FxHashSet;

use super::function_uses::{FunctionUses, UseKind};
use super::literal_fit::LiteralFit;
use super::program_definitions::ProgramDefinitions;
use super::shown_program::ShownProgram;
use super::ty::{GenericId, Type};
use super::typed::{TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf};
use crate::core::{BindingId, Literal};

pub(super) struct LiteralHold<'a> {
    program: ShownProgram<'a>,
    ty: &'a Type,
    visited: FxHashSet<(BindingId, GenericId)>,
}

impl<'a> LiteralHold<'a> {
    pub(super) fn new(program: ShownProgram<'a>, ty: &'a Type) -> Self {
        Self {
            program,
            ty,
            visited: FxHashSet::default(),
        }
    }

    pub(super) fn fits(&mut self, definition: &TypedDefinition, generic: GenericId) -> bool {
        self.visited.insert((definition.binding, generic));
        self.fits_in(&definition.value, definition.binding, generic)
    }

    fn fits_in(&mut self, expr: &TypedExpr, enclosing: BindingId, generic: GenericId) -> bool {
        let fits = match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Literal(Literal::Number(number))) => {
                expr.ty != Type::Generic(generic) || LiteralFit::fits(number.value(), self.ty)
            }
            TypedExprKind::Leaf(TypedLeaf::Global(function)) => {
                let received = self.received(*function, &expr.ty, generic);
                (received.into_iter())
                    .all(|literal| self.holds_through(*function, literal, enclosing))
            }
            _ => true,
        };
        fits && (expr.children().into_iter()).all(|child| self.fits_in(child, enclosing, generic))
    }

    fn received(&self, function: BindingId, actual: &Type, generic: GenericId) -> Vec<GenericId> {
        let Some(entry) = self.open_function(function) else {
            return Vec::new();
        };
        let given = entry.types_given(actual, UseKind::Call);
        (entry.params.iter().zip(&given.types))
            .filter(|(param, ty)| entry.is_literal(**param) && **ty == Some(Type::Generic(generic)))
            .map(|(param, _)| *param)
            .collect()
    }

    fn holds_through(
        &mut self,
        function: BindingId,
        literal: GenericId,
        caller: BindingId,
    ) -> bool {
        self.visited.contains(&(function, literal)) || self.fits_callee(function, literal, caller)
    }

    fn fits_callee(&mut self, function: BindingId, literal: GenericId, caller: BindingId) -> bool {
        let agreed = (self.open_function(function))
            .is_some_and(|entry| entry.agrees_outside(caller, literal, self.ty));
        agreed
            && (ProgramDefinitions::new(self.program.typed).find(function))
                .is_some_and(|definition| self.fits(definition, literal))
    }

    fn open_function(&self, function: BindingId) -> Option<&'a FunctionUses> {
        (self.program.report.uses_of(function)).filter(|entry| !entry.written)
    }
}
