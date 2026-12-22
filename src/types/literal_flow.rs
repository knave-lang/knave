use rustc_hash::FxHashSet;

use super::function_uses::UseKind;
use super::open_program::OpenProgram;
use super::ty::{GenericId, Type};
use super::typed::{TypedExpr, TypedExprKind, TypedLeaf};
use crate::core::{BindingId, Literal};
use crate::reader::NumberValue;

pub(super) struct PassedLiteral {
    pub(super) receiver: GenericId,
    pub(super) passed: Option<Type>,
}

impl PassedLiteral {
    pub(super) fn passes_one_of(&self, generics: &FxHashSet<GenericId>) -> bool {
        matches!(&self.passed, Some(Type::Generic(generic)) if generics.contains(generic))
    }
}

pub(super) struct LiteralFlow<'a> {
    program: OpenProgram<'a>,
    numbers: Vec<(GenericId, &'a NumberValue)>,
    passes: Vec<PassedLiteral>,
}

impl<'a> LiteralFlow<'a> {
    pub(super) fn of(program: OpenProgram<'a>) -> Self {
        let mut flow = Self {
            program,
            numbers: Vec::new(),
            passes: Vec::new(),
        };
        let typed = program.typed;
        for definition in typed.modules.iter().flat_map(|module| &module.definitions) {
            flow.collect(&definition.value);
            for operand in typed.type_texts.operands_of(definition.binding) {
                flow.collect(operand);
            }
        }
        flow
    }

    pub(super) fn numbers(&self) -> &[(GenericId, &'a NumberValue)] {
        &self.numbers
    }

    pub(super) fn passes(&self) -> &[PassedLiteral] {
        &self.passes
    }

    pub(super) fn callers_of(&self, literal: GenericId) -> FxHashSet<GenericId> {
        self.reached_from(literal, |caller, receiver, reached| {
            reached.contains(&receiver).then_some(caller)
        })
    }

    pub(super) fn joined_with(&self, literal: GenericId) -> FxHashSet<GenericId> {
        self.reached_from(literal, |caller, receiver, reached| {
            if reached.contains(&receiver) {
                Some(caller)
            } else {
                reached.contains(&caller).then_some(receiver)
            }
        })
    }

    fn reached_from(
        &self,
        literal: GenericId,
        step: impl Fn(GenericId, GenericId, &FxHashSet<GenericId>) -> Option<GenericId>,
    ) -> FxHashSet<GenericId> {
        let mut reached = FxHashSet::from_iter([literal]);
        loop {
            let known = reached.len();
            for (caller, receiver) in self.open_passes() {
                reached.extend(step(caller, receiver, &reached));
            }
            if reached.len() == known {
                return reached;
            }
        }
    }

    fn open_passes(&self) -> impl Iterator<Item = (GenericId, GenericId)> {
        self.passes.iter().filter_map(|pass| match pass.passed {
            Some(Type::Generic(caller)) if self.is_open_literal(caller) => {
                Some((caller, pass.receiver))
            }
            _ => None,
        })
    }

    fn is_open_literal(&self, generic: GenericId) -> bool {
        self.program.typed.literal_generics.contains_key(&generic)
    }

    fn collect(&mut self, expr: &'a TypedExpr) {
        match (&expr.kind, &expr.ty) {
            (
                TypedExprKind::Leaf(TypedLeaf::Literal(Literal::Number(number))),
                Type::Generic(generic),
            ) => self.numbers.push((*generic, number.value())),
            (TypedExprKind::Leaf(TypedLeaf::Global(function)), actual) => {
                self.collect_passes(*function, actual);
            }
            _ => {}
        }
        for child in expr.children() {
            self.collect(child);
        }
    }

    fn collect_passes(&mut self, function: BindingId, actual: &Type) {
        let report = self.program.report;
        let Some(entry) = report.uses_of(function).filter(|entry| !entry.written) else {
            return;
        };
        let given = entry.types_given(actual, UseKind::Call);
        let received = (entry.params.iter().copied().zip(given.types))
            .filter(|(param, _)| entry.is_literal(*param))
            .map(|(receiver, passed)| PassedLiteral { receiver, passed });
        self.passes.extend(received);
    }
}
