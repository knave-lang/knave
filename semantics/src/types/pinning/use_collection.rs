use rustc_hash::FxHashMap;

use super::generic_constructors::GenericConstructors;
use crate::core::BindingId;
use crate::source::Span;
use crate::types::function_uses::{CollectedUse, PassingWriter, UseKind, UseSite};
use crate::types::instantiation_target::InstantiationTarget;
use crate::types::program_definitions::ProgramDefinitions;
use crate::types::typed::{
    TypedArgument, TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedLeaf,
    TypedProgram,
};

type CollectedUses<'t> = FxHashMap<BindingId, Vec<CollectedUse<'t>>>;

#[derive(Clone, Copy)]
struct UsingCode {
    definition: BindingId,
    writer: PassingWriter,
}

impl UsingCode {
    fn of_definition(definition: BindingId) -> Self {
        Self {
            definition,
            writer: PassingWriter::default(),
        }
    }

    fn written_by(self, writer: PassingWriter) -> Self {
        Self { writer, ..self }
    }
}

pub(super) struct UseCollection<'t, 'r> {
    typed: &'t TypedProgram,
    targets: &'r FxHashMap<BindingId, InstantiationTarget>,
    groups: &'r FxHashMap<BindingId, usize>,
    uses: CollectedUses<'t>,
    constructors: GenericConstructors,
}

impl<'t, 'r> UseCollection<'t, 'r> {
    pub(super) fn new(
        typed: &'t TypedProgram,
        targets: &'r FxHashMap<BindingId, InstantiationTarget>,
        groups: &'r FxHashMap<BindingId, usize>,
    ) -> Self {
        Self {
            typed,
            targets,
            groups,
            uses: FxHashMap::default(),
            constructors: GenericConstructors::among(typed),
        }
    }

    pub(super) fn collected(mut self) -> (CollectedUses<'t>, GenericConstructors) {
        for definition in ProgramDefinitions::new(self.typed).reached() {
            let operands = self.typed.type_texts.operands_of(definition.binding);
            for checked in std::iter::once(&definition.value)
                .chain(operands.iter().map(|operand| &operand.value))
            {
                self.expr(checked, UsingCode::of_definition(definition.binding));
            }
        }
        (self.uses, self.constructors)
    }

    fn expr(&mut self, expr: &'t TypedExpr, code: UsingCode) {
        if let TypedExprKind::Call(callee, arguments) = &expr.kind {
            let code = code.written_by(code.writer.within(expr));
            self.callee(callee, code, (expr.span, arguments));
            self.constructors.record_call(callee, arguments);
            for argument in arguments {
                self.expr(&argument.value, code);
            }
            return;
        }
        if let Some(named) = expr.function_value() {
            let site = UseSite {
                enclosing: code.definition,
                span: expr.span,
                passing_expansion: code.writer.expansion(),
                actual: named.ty.clone(),
                kind: UseKind::Value,
            };
            let arguments = &[];
            self.record(named.binding, CollectedUse::new(site, arguments));
            return;
        }
        self.parts(expr, code);
    }

    fn parts(&mut self, expr: &'t TypedExpr, code: UsingCode) {
        match &expr.kind {
            TypedExprKind::Fn(lambda) => self.block(&lambda.body, code),
            TypedExprKind::Control(TypedControl::Block(block)) => self.block(block, code),
            TypedExprKind::Control(TypedControl::Match(matched)) => {
                self.expr(&matched.value, code);
                for arm in &matched.arms {
                    self.block(&arm.body, code);
                }
            }
            _ => {
                for child in expr.children() {
                    self.expr(child, code);
                }
            }
        }
    }

    fn block(&mut self, block: &'t TypedBlock, code: UsingCode) {
        for item in &block.items {
            match item {
                TypedBodyItem::Let(binder, value) => {
                    let writer = PassingWriter::of_value_bound_to(binder);
                    self.expr(value, code.written_by(writer));
                }
                TypedBodyItem::Expr(value) => self.expr(value, code),
            }
        }
    }

    fn callee(
        &mut self,
        callee: &'t TypedExpr,
        code: UsingCode,
        (call, arguments): (Span, &'t [TypedArgument]),
    ) {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) => {
                let site = UseSite {
                    enclosing: code.definition,
                    span: call,
                    passing_expansion: code.writer.expansion(),
                    actual: callee.ty.clone(),
                    kind: UseKind::Call,
                };
                self.record(*binding, CollectedUse::new(site, arguments));
            }
            _ => self.expr(callee, code),
        }
    }

    fn reader_of(&self, function: BindingId) -> BindingId {
        let copies = &self.typed.ownership.field_copies;
        copies.started().reader_of(function)
    }

    fn record(&mut self, function: BindingId, used: CollectedUse<'t>) {
        let target = self.reader_of(function);
        if self.groups.get(&used.enclosing()) == self.groups.get(&target) {
            return;
        }
        if self.targets.contains_key(&target) {
            self.uses.entry(target).or_default().push(used);
        }
    }
}
