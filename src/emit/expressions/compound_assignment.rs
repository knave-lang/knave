use std::sync::OnceLock;

use super::{ArgumentRole, ExpressionEmitter};
use crate::core::{ParsedTemplate, Piece, ReferenceKind, RustTemplate};
use crate::emit::type_arguments::TypeArguments;
use crate::emit::type_context::TypeContext;
use crate::source::Span;
use crate::types::{
    Borrow, PassedCall, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf, TypedStructExpr,
};

pub(super) struct CompoundAssignment {
    pub template: RustTemplate,
    pub arguments: Vec<TypedArgument>,
    pub operation: Span,
}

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
    ) -> Option<CompoundAssignment> {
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
        let target_text = self.target_text(template, target, places, types, span);
        let operands = self.operands_beside(&target_text, operator, [left, right])?;
        let first = places.len();
        let operation = value.value.span;
        let (rewritten, arguments) = if Self::leaves_places_alone(&operands.value.value) {
            let arguments = vec![operands.place.clone(), operands.value.clone()];
            (format!("{{0}} {operator}= {{1}}"), arguments)
        } else {
            let assigned = Self::in_written_order(&operands, operator, first);
            let read = operands.in_written_order().into_iter();
            let arguments = places.iter().chain(read).cloned().collect();
            (format!("{target} = {assigned}"), arguments)
        };
        Some(CompoundAssignment {
            template: RustTemplate {
                template: rewritten.into(),
                ..template.clone()
            },
            arguments,
            operation,
        })
    }

    fn in_written_order(operands: &Operands, operator: &str, first: usize) -> String {
        let second = first + 1;
        let (current, computed) = (Self::READ_PLACE, Self::COMPUTED_VALUE);
        let statements = if operands.place_first {
            format!(
                "let {current} = {{{first}}}; let {computed} = {{{second}}}; {current} {operator} {computed}"
            )
        } else {
            format!("let {computed} = {{{first}}}; {computed} {operator} {{{second}}}")
        };
        format!("{{{{ {statements} }}}}")
    }

    fn target_text(
        &mut self,
        template: &RustTemplate,
        target: &str,
        places: &[TypedArgument],
        types: &TypeArguments<'_>,
        span: Span,
    ) -> String {
        let target_template = RustTemplate {
            template: target.into(),
            ..template.clone()
        };
        self.template_call(&target_template, places, types.clone(), span)
            .text()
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
