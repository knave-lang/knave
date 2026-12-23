use rustc_hash::FxHashSet;

use super::open_number::OpenNumber;
use super::open_numbers::OpenNumbers;
use super::open_program::OpenProgram;
use super::ty::{GenericId, Type};
use super::typed::{TypedExpr, TypedExprKind, TypedLeaf};
use crate::core::BindingId;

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
    numbers: Vec<OpenNumber<'a>>,
    passes: Vec<PassedLiteral>,
}

impl<'a> LiteralFlow<'a> {
    pub(super) fn of(program: OpenProgram<'a>) -> Self {
        let mut flow = Self {
            program,
            numbers: Vec::new(),
            passes: Vec::new(),
        };
        let typed = program.typed();
        for definition in typed.modules.iter().flat_map(|module| &module.definitions) {
            for expr in typed.type_texts.value_and_operands_of(definition) {
                flow.collect(expr);
            }
        }
        flow
    }

    pub(super) fn numbers(&self) -> &[OpenNumber<'a>] {
        &self.numbers
    }

    pub(super) fn passes(&self) -> &[PassedLiteral] {
        &self.passes
    }

    pub(super) fn callers_of(&self, literal: GenericId) -> FxHashSet<GenericId> {
        self.grown_from(
            FxHashSet::from_iter([literal]),
            |caller, receiver, reached| reached.contains(&receiver).then_some(caller),
        )
    }

    pub(super) fn joined_with(&self, literal: GenericId) -> FxHashSet<GenericId> {
        self.grown_from(
            FxHashSet::from_iter([literal]),
            |caller, receiver, reached| {
                if reached.contains(&receiver) {
                    Some(caller)
                } else {
                    reached.contains(&caller).then_some(receiver)
                }
            },
        )
    }

    pub(super) fn grown_from(
        &self,
        mut reached: FxHashSet<GenericId>,
        step: impl Fn(GenericId, GenericId, &FxHashSet<GenericId>) -> Option<GenericId>,
    ) -> FxHashSet<GenericId> {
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
            Some(Type::Generic(caller)) if self.program.is_open_literal(caller) => {
                Some((caller, pass.receiver))
            }
            _ => None,
        })
    }

    fn collect(&mut self, expr: &'a TypedExpr) {
        self.numbers.extend(OpenNumbers::held_by(expr).all());
        if let TypedExprKind::Leaf(TypedLeaf::Global(function)) = &expr.kind {
            self.collect_passes(*function, &expr.ty);
        }
        for child in expr.children() {
            self.collect(child);
        }
    }

    fn collect_passes(&mut self, function: BindingId, actual: &Type) {
        let Some(entry) = self.program.uses_of(function) else {
            return;
        };
        let target = entry.target();
        let given = target.types_given(actual);
        let received = given
            .given_to_each(target.literals())
            .map(|(receiver, passed)| PassedLiteral {
                receiver,
                passed: passed.cloned(),
            });
        self.passes.extend(received);
    }
}
