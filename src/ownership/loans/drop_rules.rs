use std::cell::RefCell;
use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::argument_stores::{ArgumentStore, ArgumentStores};
use super::lasting_temporaries::LastingTemporaries;
use super::scope_notes::ScopeNote;
use crate::core::{
    BindingId, ParsedTemplate, PlaceholderOrder, RustTemplate, TemplateExpression, UnaryOperator,
};
use crate::ownership::promoted_constants::PromotedConstants;
use crate::types::owners::LentLocals;
use crate::types::{
    DefinitionTable, PassedCall, TypedControl, TypedExpr, TypedExprKind, TypedLambda, TypedMatch,
    TypedPattern, TypedProgram,
};

pub struct DropRules<'p> {
    program: &'p TypedProgram,
    definitions: DefinitionTable<'p>,
    binding_templates: RefCell<FxHashMap<Rc<str>, bool>>,
}

impl<'p> DropRules<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            definitions: DefinitionTable::of(program),
            binding_templates: RefCell::default(),
        }
    }

    pub fn stores_of(&self, call: PassedCall<'_>) -> Vec<ArgumentStore> {
        ArgumentStores::new(self.program, &self.definitions).of_call(call)
    }

    pub fn called_function(&self, callee: &TypedExpr) -> Option<(BindingId, &TypedLambda)> {
        let (definition, lambda) = self.definitions.called_definition(callee)?.with_lambda()?;
        Some((definition.binding, lambda))
    }

    pub fn builds_a_temporary(&self, value: &TypedExpr) -> bool {
        !PromotedConstants::new(self.program).is_promoted(value) && !self.names_a_place(value)
    }

    fn names_a_place(&self, value: &TypedExpr) -> bool {
        PassedCall::of(value)
            .and_then(|call| self.definitions.called_template(call.callee))
            .is_some_and(|template| {
                (template.texts()).any(|text| {
                    ParsedTemplate::parse(text).is_ok_and(|parsed| {
                        (parsed.operation().expression()).is_ok_and(Self::is_place)
                    })
                })
            })
    }

    fn is_place(expression: &TemplateExpression<'_>) -> bool {
        matches!(
            expression.unwrapped(),
            TemplateExpression::Field(_)
                | TemplateExpression::Index(..)
                | TemplateExpression::Unary(UnaryOperator::Dereference, _)
        )
    }

    pub fn binds_apart(&self, matched: &TypedMatch) -> bool {
        TypedPattern::sole_sure_arm(matched, self.program).is_some()
    }

    pub fn notes_of_a_local<'e>(&self, value: &'e TypedExpr) -> Vec<ScopeNote<'e>> {
        if !self.program.type_holds_borrow(&value.ty) {
            return self.notes_of_its_block(value);
        }
        let mut notes = self.notes_of_its_block(value);
        notes.push(self.lasting(value));
        notes
    }

    pub fn notes_of<'e>(&self, value: &'e TypedExpr) -> Option<ScopeNote<'e>> {
        match &value.kind {
            TypedExprKind::Control(TypedControl::Block(block)) if value.holds_written_type() => {
                Some(ScopeNote::Joined(block))
            }
            _ => PassedCall::of(value)
                .filter(|call| self.may_bind_its_arguments(call.callee))
                .map(|_| self.lasting(value)),
        }
    }

    fn lasting<'e>(&self, value: &'e TypedExpr) -> ScopeNote<'e> {
        ScopeNote::Lasting(LastingTemporaries::lent_by(self.program, value))
    }

    fn notes_of_its_block<'e>(&self, value: &'e TypedExpr) -> Vec<ScopeNote<'e>> {
        let TypedExprKind::Control(TypedControl::Block(block)) = &value.kind else {
            return Vec::new();
        };
        match value.let_block_value() {
            Some(inner) => {
                let mut notes = self.notes_of_its_block(inner);
                notes.push(ScopeNote::Joined(block));
                notes
            }
            None if self.program.type_holds_borrow(&value.ty) => {
                vec![ScopeNote::Lent(block, LentLocals::of(self.program, block))]
            }
            None => Vec::new(),
        }
    }

    fn may_bind_its_arguments(&self, callee: &TypedExpr) -> bool {
        let Some(template) = self.definitions.called_template(callee) else {
            return false;
        };
        let known = (self.binding_templates.borrow())
            .get(&template.template)
            .copied();
        known.unwrap_or_else(|| {
            let binds = Self::repeats_or_reorders_arguments(template);
            (self.binding_templates.borrow_mut()).insert(template.template.clone(), binds);
            binds
        })
    }

    fn repeats_or_reorders_arguments(template: &RustTemplate) -> bool {
        (template.texts()).any(|text| {
            ParsedTemplate::parse(text)
                .is_ok_and(|parsed| PlaceholderOrder::of(&parsed).repeats_or_reorders_arguments())
        })
    }
}
