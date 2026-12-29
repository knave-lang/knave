use std::rc::Rc;

use rustc_hash::FxHashSet;

use super::expression_linking::ExpressionLinking;
use super::passage::Passage;
use crate::core::{BindingId, BindingKind, FieldLabel};
use crate::diagnostic::Diagnostic;
use crate::ownership::StructUpdateOrder;
use crate::run::node::{Access, Construction, Node, RecordNode};
use crate::run::problems::UninterpretedForm;
use crate::run::update_order::UpdateOrder;
use crate::run::value::Value;
use crate::source::Span;
use crate::types::{
    EnumCases, FieldOrder, Type, TypedExpr, TypedProgram, TypedStructExpr, Unborrowed,
};

pub struct RecordLinker<'p, 'l> {
    program: &'p TypedProgram,
    destroyed: Rc<FxHashSet<BindingId>>,
    expressions: &'l mut dyn ExpressionLinking,
}

impl<'p, 'l> RecordLinker<'p, 'l> {
    pub fn new(
        program: &'p TypedProgram,
        destroyed: Rc<FxHashSet<BindingId>>,
        expressions: &'l mut dyn ExpressionLinking,
    ) -> Self {
        Self {
            program,
            destroyed,
            expressions,
        }
    }

    pub fn structure(
        &mut self,
        structure: &TypedStructExpr,
        ty: &Type,
        span: Span,
    ) -> Result<Node, Diagnostic> {
        match structure {
            TypedStructExpr::New(binding, fields) => self.new_record((*binding, fields), ty, span),
            TypedStructExpr::Update(binding, base, fields) => {
                self.update((*binding, fields), (base, ty), span)
            }
            TypedStructExpr::Field(owner, label) => self.field(owner, label, ty),
        }
    }

    fn new_record(
        &mut self,
        (binding, fields): (BindingId, &[(FieldLabel, TypedExpr)]),
        ty: &Type,
        span: Span,
    ) -> Result<Node, Diagnostic> {
        self.check_kept(binding, span)?;
        let parts = self.fields(fields, ty, span)?;
        Ok(Node::Record(Construction::New(RecordNode {
            variant: Value::STRUCT_VARIANT,
            parts,
        })))
    }

    fn update(
        &mut self,
        (binding, fields): (BindingId, &[(FieldLabel, TypedExpr)]),
        (base, ty): (&TypedExpr, &Type),
        span: Span,
    ) -> Result<Node, Diagnostic> {
        self.check_kept(binding, span)?;
        let changed = self.fields(fields, ty, span)?;
        let order = match StructUpdateOrder::of(base) {
            StructUpdateOrder::FieldsBeforePlace(_) => UpdateOrder::PartsFirst,
            StructUpdateOrder::BaseFirst => UpdateOrder::BaseFirst,
        };
        let base = Box::new(self.expressions.link(base, ty)?);
        Ok(Node::Record(Construction::Update(base, order, changed)))
    }

    pub fn variant(
        &mut self,
        binding: BindingId,
        (arguments, order): (&[TypedExpr], &FieldOrder),
        expr: &TypedExpr,
    ) -> Result<Node, Diagnostic> {
        let BindingKind::Variant(_, info) = self.program.bindings.get(binding).kind() else {
            unreachable!("a variant expression names a variant")
        };
        self.check_kept(info.owner, expr.span)?;
        let payload = self.payload(binding, &expr.ty);
        let parts = (arguments.iter().enumerate())
            .map(|(written, argument)| {
                let field = order.field_of(written);
                Ok((field, self.expressions.link(argument, &payload[field])?))
            })
            .collect::<Result<_, Diagnostic>>()?;
        Ok(Node::Record(Construction::New(RecordNode {
            variant: info.index,
            parts,
        })))
    }

    fn check_kept(&self, binding: BindingId, span: Span) -> Result<(), Diagnostic> {
        if self.destroyed.contains(&binding) {
            return Err(self.refused(UninterpretedForm::VALUE_WITH_DESTRUCTOR, span));
        }
        Ok(())
    }

    fn fields(
        &mut self,
        fields: &[(FieldLabel, TypedExpr)],
        owner: &Type,
        span: Span,
    ) -> Result<Vec<(usize, Node)>, Diagnostic> {
        (fields.iter())
            .map(|(label, value)| {
                let (position, field) = self.part(owner, label, span)?;
                Ok((position, self.expressions.link(value, &field)?))
            })
            .collect()
    }

    fn field(
        &mut self,
        owner: &TypedExpr,
        label: &FieldLabel,
        ty: &Type,
    ) -> Result<Node, Diagnostic> {
        let (position, field) = self.part(&owner.ty, label, label.span)?;
        let owner = (self.expressions).link(owner, Unborrowed::of(&owner.ty))?;
        let part = Node::Access(Access::Part(Box::new(owner), position));
        Ok(Passage::between(&field, ty).of(part))
    }

    fn payload(&self, variant: BindingId, owner: &Type) -> Vec<Type> {
        let Type::Named(_, arguments) = owner else {
            unreachable!("a variant expression has a named type")
        };
        EnumCases::new(self.program.declarations.types(), &self.program.bindings)
            .payload_of(variant, arguments)
    }

    fn part(
        &self,
        owner: &Type,
        label: &FieldLabel,
        span: Span,
    ) -> Result<(usize, Type), Diagnostic> {
        let structs = self.program.declarations.types().structs();
        (structs.behind(owner))
            .and_then(|owner| {
                (owner
                    .definition
                    .instantiated_fields(owner.arguments)
                    .into_iter()
                    .enumerate())
                .find(|(_, (name, _))| *name == label.name)
                .map(|(position, (_, field))| (position, field))
            })
            .ok_or_else(|| self.refused(UninterpretedForm::FIELD_OF_FOREIGN_TYPE, span))
    }

    fn refused(&self, form: UninterpretedForm, span: Span) -> Diagnostic {
        self.expressions.refused(form, span)
    }
}
