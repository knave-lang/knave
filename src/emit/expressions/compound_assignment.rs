use std::sync::OnceLock;

use super::{ArgumentRole, ExpressionEmitter};
use crate::core::{ParsedTemplate, Piece, ReferenceKind, RustTemplate};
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

struct AssignmentTemplate<'t> {
    template: &'t RustTemplate,
    types: &'t TypeArguments<'t>,
    span: Span,
}

impl AssignmentTemplate<'_> {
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
    const ONLY_PLACE: &'static str = "{0}";
    const READ_PLACE: &'static str = "{!current}";
    const COMPUTED_VALUE: &'static str = "{!value}";

    pub(super) fn compound_assignment(
        &mut self,
        template: &RustTemplate,
        arguments: &[TypedArgument],
        types: &TypeArguments<'_>,
        span: Span,
    ) -> Option<Code> {
        let (value, places) = arguments.split_last()?;
        let assigned = format!(" = {{{}}}", places.len());
        let target = template.template.strip_suffix(assigned.as_str())?;
        let TypedExprKind::Call(callee, operands) = &value.value.kind else {
            return None;
        };
        let [left, right] = operands.as_slice() else {
            return None;
        };
        let operator = self.compound_operator(callee, &value.value.ty)?;
        if !places.iter().all(|place| self.is_steady(&place.value)) {
            return None;
        }
        let assignment = AssignmentTemplate {
            template,
            types,
            span,
        };
        let written = assignment.emit_part(self, target, places);
        let read = ChangedPlace::read_by(places);
        let read_text = match &read {
            Some(read) => (assignment.emit_part(self, target.trim_start_matches('*'), read)).text(),
            None => written.text(),
        };
        let operands = self.operands_beside(&read_text, operator, [left, right])?;
        let operation = value.value.span;
        if Self::leaves_places_alone(&operands.value.value) {
            let (target, places) = match read {
                Some(_) => (target, places),
                None => (Self::ONLY_PLACE, std::slice::from_ref(operands.place)),
            };
            let compound = format!("{target} {operator}= {{{}}}", places.len());
            let sides = [places, std::slice::from_ref(operands.value)].concat();
            let compound = assignment.emit_part(self, &compound, &sides);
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
        let TypedExprKind::Leaf(TypedLeaf::Global(binding)) = callee.kind else {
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
                    TypedExprKind::Leaf(TypedLeaf::Global(_) | TypedLeaf::Rust(_))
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
