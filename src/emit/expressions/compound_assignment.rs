use std::sync::OnceLock;

use super::{ArgumentRole, ExpressionEmitter};
use crate::core::{AssigningTemplate, ParsedTemplate, Piece, ReferenceKind, RustTemplate};
use crate::emit::changed_place::ChangedPlace;
use crate::emit::fragment::{Code, Precedence};
use crate::emit::type_arguments::TypeArguments;
use crate::emit::type_context::TypeContext;
use crate::source::Span;
use crate::types::{
    Borrow, PassedCall, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf, TypedStructExpr,
};

struct ElementRead;

impl ElementRead {
    const TEMPLATE: &'static str = "&{0}[{1}]";

    fn matches(template: &str) -> bool {
        ParsedTemplate::parse(template).is_ok_and(|parsed| {
            parsed
                .pieces()
                .iter()
                .map(Piece::unconverted)
                .eq(Self::parsed().pieces().iter().cloned())
        })
    }

    fn parsed() -> &'static ParsedTemplate {
        static PARSED: OnceLock<ParsedTemplate> = OnceLock::new();
        PARSED.get_or_init(|| {
            ParsedTemplate::parse(Self::TEMPLATE).expect("the element read is a template")
        })
    }
}

struct Operands<'e> {
    place: &'e TypedArgument,
    value: &'e TypedArgument,
    place_first: bool,
}

impl<'e> Operands<'e> {
    fn in_written_order(&self) -> [&'e TypedArgument; 2] {
        if self.place_first {
            [self.place, self.value]
        } else {
            [self.value, self.place]
        }
    }
}

struct AssignedOperation<'e> {
    callee: &'e TypedExpr,
    sides: [&'e TypedArgument; 2],
}

impl<'e> AssignedOperation<'e> {
    fn of(value: &'e TypedExpr) -> Option<Self> {
        let TypedExprKind::Call(callee, operands) = &value.kind else {
            return None;
        };
        let [left, right] = operands.as_slice() else {
            return None;
        };
        Some(Self {
            callee,
            sides: [left, right],
        })
    }
}

struct AssignmentTemplate<'t> {
    template: &'t RustTemplate,
    target: &'t str,
    places: &'t [TypedArgument],
    types: &'t TypeArguments<'t>,
    span: Span,
}

impl AssignmentTemplate<'_> {
    const ONLY_PLACE: &'static str = "{0}";

    fn read_text(&self, emitter: &mut ExpressionEmitter, written: &Code) -> String {
        match ChangedPlace::read_by(self.places) {
            Some(read) => {
                let target = self.target.trim_start_matches('*');
                self.emit_part(emitter, target, &read).text()
            }
            None => written.text(),
        }
    }

    fn compound(
        &self,
        emitter: &mut ExpressionEmitter,
        operands: &Operands,
        operator: &str,
    ) -> Code {
        let (target, places) = match ChangedPlace::read_by(self.places) {
            Some(_) => (self.target, self.places),
            None => (Self::ONLY_PLACE, std::slice::from_ref(operands.place)),
        };
        let compound = format!("{target} {operator}= {{{}}}", places.len());
        let sides = [places, std::slice::from_ref(operands.value)].concat();
        self.emit_part(emitter, &compound, &sides)
    }

    fn emit_part(
        &self,
        emitter: &mut ExpressionEmitter,
        part: &str,
        arguments: &[TypedArgument],
    ) -> Code {
        let part = RustTemplate {
            template: part.into(),
            ..self.template.clone()
        };
        emitter.template_call(&part, arguments, self.types.clone(), self.span)
    }
}

impl ExpressionEmitter<'_> {
    const COMMUTING_OPERATORS: [&'static str; 2] = ["+", "*"];
    const READ_PLACE: &'static str = "{!current}";
    const COMPUTED_VALUE: &'static str = "{!value}";

    pub(super) fn compound_assignment(
        &mut self,
        template: &RustTemplate,
        arguments: &[TypedArgument],
        types: &TypeArguments<'_>,
        span: Span,
    ) -> Option<Code> {
        let assigning = AssigningTemplate::of(&template.template, arguments.len())?;
        let target = assigning.target();
        let value = &arguments[assigning.value_position()];
        let places = &arguments[..assigning.value_position()];
        let assigned = AssignedOperation::of(&value.value)?;
        let operator = self.compound_operator(assigned.callee, &value.value.ty)?;
        if !places.iter().all(|place| self.is_steady(&place.value)) {
            return None;
        }
        let assignment = AssignmentTemplate {
            template,
            target,
            places,
            types,
            span,
        };
        let written = assignment.emit_part(self, target, places);
        let read_text = assignment.read_text(self, &written);
        let operands = self.operands_beside(&read_text, operator, assigned.sides)?;
        let operation = value.value.span;
        if Self::leaves_places_alone(&operands.value.value) {
            let compound = assignment.compound(self, &operands, operator);
            return Some(compound.spanned(operation));
        }
        let block = Self::block_in_written_order(&operands, operator);
        let operands = operands.in_written_order().map(Clone::clone);
        let block = assignment.emit_part(self, &block, &operands);
        Some(Code::joined(
            vec![written, Code::atom(" = "), block.spanned(operation)],
            Precedence::Operator,
        ))
    }

    fn block_in_written_order(operands: &Operands, operator: &str) -> String {
        let (current, computed) = (Self::READ_PLACE, Self::COMPUTED_VALUE);
        let statements = if operands.place_first {
            format!(
                "let {current} = {{0}}; let {computed} = {{1}}; {current} {operator} {computed}"
            )
        } else {
            format!("let {computed} = {{0}}; {computed} {operator} {{1}}")
        };
        format!("{{{{ {statements} }}}}")
    }

    fn operands_beside<'e>(
        &mut self,
        target_text: &str,
        operator: &str,
        [left, right]: [&'e TypedArgument; 2],
    ) -> Option<Operands<'e>> {
        if self.names_place(left, target_text) {
            return Some(Operands {
                place: left,
                value: right,
                place_first: true,
            });
        }
        let commutes = Self::COMMUTING_OPERATORS.contains(&operator);
        (commutes && self.names_place(right, target_text)).then_some(Operands {
            place: right,
            value: left,
            place_first: false,
        })
    }

    fn names_place(&mut self, operand: &TypedArgument, target_text: &str) -> bool {
        self.argument(operand, TypeContext::Known, ArgumentRole::Ordinary)
            .text()
            == target_text
    }

    fn is_steady(&self, expr: &TypedExpr) -> bool {
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(_) | TypedLeaf::Literal(_)) => true,
            TypedExprKind::Deref(value)
            | TypedExprKind::Borrow(ReferenceKind::Shared, value)
            | TypedExprKind::Struct(TypedStructExpr::Field(value, _)) => self.is_steady(value),
            TypedExprKind::Call(callee, arguments) => {
                self.is_pure_read(callee, &expr.ty)
                    && arguments
                        .iter()
                        .all(|argument| self.is_steady(&argument.value))
            }
            _ => false,
        }
    }

    fn is_pure_read(&self, callee: &TypedExpr, ty: &Type) -> bool {
        self.reads_element(callee) || self.compound_operator(callee, ty).is_some()
    }

    fn reads_element(&self, callee: &TypedExpr) -> bool {
        let TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) = callee.kind else {
            return false;
        };
        self.called_templates()
            .of_definition(binding, &callee.ty)
            .is_some_and(|template| ElementRead::matches(&template.template))
    }

    fn leaves_places_alone(expr: &TypedExpr) -> bool {
        let changes = match &expr.kind {
            _ if let Some(PassedCall { callee, arguments }) = PassedCall::of(expr) => {
                !matches!(
                    callee.kind,
                    TypedExprKind::Leaf(TypedLeaf::Global(_, _) | TypedLeaf::Rust(_))
                ) || !arguments.iter().all(Self::passes_unchanged)
            }
            _ => false,
        };
        !changes && expr.children().into_iter().all(Self::leaves_places_alone)
    }

    fn passes_unchanged(argument: &TypedArgument) -> bool {
        !matches!(argument.borrow, Borrow::Mutable | Borrow::Reborrow)
            && !matches!(argument.value.ty, Type::Mut(..))
    }
}
