use std::rc::Rc;

use rustc_hash::FxHashSet;

use super::expression_linking::ExpressionLinking;
use crate::core::{BindingId, BindingKind, FieldLabel};
use crate::diagnostic::Diagnostic;
use crate::ownership::StructUpdateOrder;
use crate::run::node::{Access, Construction, Node, RecordNode, UpdateOrder};
use crate::run::problems::UninterpretedForm;
use crate::run::value::Value;
use crate::source::Span;
use crate::types::{FieldOrder, StructDefinition, Type, TypedExpr, TypedProgram, TypedStructExpr};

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
            TypedStructExpr::New(binding, fields) => self.new_record(*binding, fields, span),
            TypedStructExpr::Update(binding, base, fields) => {
                self.update((*binding, fields), base, span)
            }
            TypedStructExpr::Field(owner, label) => self.field(owner, label, ty),
        }
    }

    fn new_record(
        &mut self,
        binding: BindingId,
        fields: &[(FieldLabel, TypedExpr)],
        span: Span,
    ) -> Result<Node, Diagnostic> {
        self.check_kept(binding, span)?;
        let parts = self.fields(binding, fields, span)?;
        Ok(Node::Record(Construction::New(RecordNode {
            variant: Value::FIRST_VARIANT,
            parts,
        })))
    }

    fn update(
        &mut self,
        (binding, fields): (BindingId, &[(FieldLabel, TypedExpr)]),
        base: &TypedExpr,
        span: Span,
    ) -> Result<Node, Diagnostic> {
        self.check_kept(binding, span)?;
        let changed = self.fields(binding, fields, span)?;
        let order = match StructUpdateOrder::of(base) {
            StructUpdateOrder::FieldsBeforePlace(_) => UpdateOrder::PartsFirst,
            StructUpdateOrder::BaseFirst => UpdateOrder::BaseFirst,
        };
        let base = Box::new(self.expressions.link(base)?);
        Ok(Node::Record(Construction::Update(base, order, changed)))
    }

    pub fn variant(
        &mut self,
        binding: BindingId,
        (arguments, order): (&[TypedExpr], &FieldOrder),
        span: Span,
    ) -> Result<Node, Diagnostic> {
        let BindingKind::Variant(_, info) = self.program.bindings.get(binding).kind() else {
            unreachable!("a variant expression names a variant")
        };
        self.check_kept(info.owner, span)?;
        let parts = (arguments.iter().enumerate())
            .map(|(written, argument)| {
                Ok((order.field_of(written), self.expressions.link(argument)?))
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
        binding: BindingId,
        fields: &[(FieldLabel, TypedExpr)],
        span: Span,
    ) -> Result<Vec<(usize, Node)>, Diagnostic> {
        let definition = self.program.declarations.types().structs().get(binding);
        (fields.iter())
            .map(|(label, value)| {
                let position = self.position(definition, label, span)?;
                Ok((position, self.expressions.link(value)?))
            })
            .collect()
    }

    fn field(
        &mut self,
        owner: &TypedExpr,
        label: &FieldLabel,
        ty: &Type,
    ) -> Result<Node, Diagnostic> {
        let structs = self.program.declarations.types().structs();
        let definition = structs.behind(&owner.ty).map(|behind| behind.definition);
        let position = self.position(definition, label, label.span)?;
        let owner = Box::new(self.expressions.link(owner)?);
        let part = Node::Access(Access::Part(owner, position));
        Ok(match ty.innermost_referent() {
            Type::Mut(..) => Node::Access(Access::Borrow(Box::new(part))),
            _ => part,
        })
    }

    fn position(
        &self,
        definition: Option<&StructDefinition>,
        label: &FieldLabel,
        span: Span,
    ) -> Result<usize, Diagnostic> {
        definition
            .and_then(|definition| {
                (definition.fields.iter()).position(|(name, _)| *name == label.name)
            })
            .ok_or_else(|| self.refused(UninterpretedForm::FIELD_OF_FOREIGN_TYPE, span))
    }

    fn refused(&self, form: UninterpretedForm, span: Span) -> Diagnostic {
        self.expressions.refused(form, span)
    }
}
