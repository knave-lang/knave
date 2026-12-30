use std::rc::Rc;

use super::access_linker::AccessLinker;
use super::call_parameters::CallParameters;
use super::call_sites::CallSites;
use super::definition_linker::DefinitionLinker;
use super::error_conversions::ErrorConversions;
use super::expression_linking::ExpressionLinking;
use super::function_body::FunctionBody;
use super::linked_leaf::LinkedLeaf;
use super::linked_literal::LinkedLiteral;
use super::links::Links;
use super::passage::Passage;
use super::pattern_linker::PatternLinker;
use super::record_linker::RecordLinker;
use super::scope_layout::ScopeLayout;
use super::scopes::Scopes;
use crate::diagnostic::Diagnostic;
use crate::ownership::TailLoop;
use crate::run::capture_holding::CaptureHolding;
use crate::run::closure_node::ClosureNode;
use crate::run::function::Function;
use crate::run::leaf::Leaf;
use crate::run::node::{Arm, Branches, Call, Callee, Control, NextParameter, Node, Store};
use crate::run::problems::{RunProblems, UninterpretedForm};
use crate::source::Span;
use crate::types::{
    TryErrorConversion, Type, TypedArgument, TypedBlock, TypedBodyItem, TypedControl,
    TypedDefinition, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedMatch, TypedProgram,
    Unborrowed,
};

pub struct BodyLinker<'l, 'p> {
    program: &'p TypedProgram,
    links: &'l mut Links<'p>,
    sites: CallSites,
    scopes: Scopes,
    bodies: Vec<FunctionBody>,
}

#[derive(Clone, Copy)]
enum Position {
    Tail,
    Inner,
}

impl<'l, 'p> BodyLinker<'l, 'p> {
    pub fn new(program: &'p TypedProgram, links: &'l mut Links<'p>, sites: CallSites) -> Self {
        Self {
            program,
            links,
            sites,
            scopes: Scopes::default(),
            bodies: Vec::new(),
        }
    }

    pub fn function(
        mut self,
        definition: &TypedDefinition,
        lambda: &TypedLambda,
    ) -> Result<Function, Diagnostic> {
        let tail_loop = TailLoop::of(definition.binding, lambda);
        let (body, layout) = self.body(lambda, tail_loop, &definition.value.ty)?;
        Ok(Function {
            slots: layout.slots,
            body,
        })
    }

    pub fn constant(mut self, value: &TypedExpr) -> Result<Function, Diagnostic> {
        self.scopes.enter(&[]);
        let body = self.link(value, &value.ty)?;
        Ok(Function {
            slots: self.scopes.leave().slots,
            body,
        })
    }

    fn body(
        &mut self,
        lambda: &TypedLambda,
        tail_loop: Option<TailLoop>,
        ty: &Type,
    ) -> Result<(Node, ScopeLayout), Diagnostic> {
        self.scopes.enter(&lambda.params);
        let function = FunctionBody::of(lambda, ty, tail_loop);
        let result = function.result().clone();
        self.bodies.push(function);
        let body = self.block(&lambda.body, &result, Position::Tail)?;
        self.bodies.pop();
        Ok((body, self.scopes.leave()))
    }

    fn closure(&mut self, lambda: &TypedLambda, ty: &Type) -> Result<Node, Diagnostic> {
        let (body, layout) = self.body(lambda, TailLoop::of_closure(lambda), ty)?;
        let slots = layout.slots;
        Ok(Node::Leaf(Leaf::Closure(ClosureNode {
            function: self.links.add_function(Function { slots, body }),
            captures: layout.captures,
            holding: if lambda.facts.is_move() {
                CaptureHolding::Copies
            } else {
                CaptureHolding::Cells
            },
        })))
    }

    fn block(
        &mut self,
        block: &TypedBlock,
        taken: &Type,
        position: Position,
    ) -> Result<Node, Diagnostic> {
        let last = block.items.len().saturating_sub(1);
        let nodes = (block.items.iter().enumerate())
            .map(|(index, item)| match item {
                TypedBodyItem::Let(binder, value) => {
                    let value = Box::new(self.link(value, &binder.ty)?);
                    let slot = self.scopes.bind(binder.binding);
                    Ok(Node::Store(Store::Let(slot, value)))
                }
                TypedBodyItem::Expr(expr) if index == last => self.link_at(expr, taken, position),
                TypedBodyItem::Expr(expr) => self.link(expr, &expr.ty),
            })
            .collect::<Result<_, Diagnostic>>()?;
        Ok(Node::Control(Control::Sequence(nodes)))
    }

    fn link_at(
        &mut self,
        expr: &TypedExpr,
        taken: &Type,
        position: Position,
    ) -> Result<Node, Diagnostic> {
        let held = match (&expr.kind, position) {
            (_, Position::Tail)
                if let Some((recurrence, parameters)) = (self.bodies.last())
                    .and_then(|body| Some((body.recurrence(expr)?, body.parameters()))) =>
            {
                self.recur(recurrence, &parameters)
            }
            (TypedExprKind::Control(control), _) => self.control(control, &expr.ty, position),
            _ => self.expression(expr),
        }?;
        Ok(Passage::between(&expr.ty, taken).of(held))
    }

    fn recur(
        &mut self,
        (tail_loop, arguments): (Rc<TailLoop>, &[TypedArgument]),
        parameters: &[Type],
    ) -> Result<Node, Diagnostic> {
        (tail_loop.parameters().iter().zip(parameters))
            .zip(arguments)
            .map(|((parameter, ty), argument)| {
                if tail_loop.writes_through(*parameter, argument) {
                    (self.link(&argument.value, ty.referent())).map(NextParameter::WrittenThrough)
                } else {
                    self.link(&argument.value, ty).map(NextParameter::Rebound)
                }
            })
            .collect::<Result<_, Diagnostic>>()
            .map(|next| Node::Control(Control::Recur(next)))
    }

    fn control(
        &mut self,
        control: &TypedControl,
        taken: &Type,
        position: Position,
    ) -> Result<Node, Diagnostic> {
        match control {
            TypedControl::Block(block) => self.block(block, taken, position),
            TypedControl::If(test, then, otherwise) => {
                Ok(Node::Control(Control::If(Box::new(Branches {
                    test: self.link(test, Unborrowed::of(&test.ty))?,
                    then: self.link_at(then, taken, position)?,
                    otherwise: self.link_at(otherwise, taken, position)?,
                }))))
            }
            TypedControl::Match(matched) => self.select(matched, taken, position),
        }
    }

    fn select(
        &mut self,
        matched: &TypedMatch,
        taken: &Type,
        position: Position,
    ) -> Result<Node, Diagnostic> {
        let value = Box::new(self.link(&matched.value, &matched.value.ty)?);
        let arms = (matched.arms.iter())
            .map(|arm| {
                let pattern = PatternLinker::new(self.program, &mut self.scopes)
                    .link(&arm.pattern, &matched.value.ty)
                    .map_err(|form| self.refused(form, arm.pattern.span))?;
                let body = self.block(&arm.body, taken, position)?;
                Ok(Arm { pattern, body })
            })
            .collect::<Result<_, Diagnostic>>()?;
        Ok(Node::Control(Control::Match(value, arms)))
    }

    fn expression(&mut self, expr: &TypedExpr) -> Result<Node, Diagnostic> {
        match &expr.kind {
            TypedExprKind::Leaf(leaf) => self.leaf(leaf, expr),
            TypedExprKind::Fn(lambda) => self.closure(lambda, &expr.ty),
            TypedExprKind::Call(callee, arguments) => self.call((callee, arguments), expr.span),
            _ => self.operation(expr),
        }
    }

    fn operation(&mut self, expr: &TypedExpr) -> Result<Node, Diagnostic> {
        match &expr.kind {
            TypedExprKind::Try { value, conversion } => self.propagate(value, *conversion),
            TypedExprKind::Struct(structure) => {
                (self.records()).structure(structure, &expr.ty, expr.span)
            }
            TypedExprKind::Variant(binding, arguments, order) => {
                (self.records()).variant(*binding, (arguments, order), expr)
            }
            _ => AccessLinker::new(self).link(expr),
        }
    }

    fn records(&mut self) -> RecordLinker<'p, '_> {
        RecordLinker::new(self.program, self.links.destroyed_types(), self)
    }

    fn leaf(&mut self, leaf: &TypedLeaf, expr: &TypedExpr) -> Result<Node, Diagnostic> {
        match leaf {
            TypedLeaf::Literal(literal) => LinkedLiteral::value(literal, &expr.ty)
                .map(|value| Node::Leaf(Leaf::Value(value)))
                .ok_or_else(|| self.refused(UninterpretedForm::NUMBER_OF_OPEN_TYPE, expr.span)),
            TypedLeaf::Local(binding) => Ok(Node::Leaf(Leaf::Local(self.scopes.slot(*binding)))),
            TypedLeaf::Global(..) | TypedLeaf::Rust(_) => {
                let definition = self.definition(expr)?;
                Ok(definition.map_or_else(
                    || unreachable!("a global or a template links to a definition"),
                    |leaf| leaf.value(&expr.ty, self.links),
                ))
            }
            TypedLeaf::MacroCode(_) => unreachable!("macro code is not linked"),
        }
    }

    fn definition(&mut self, expr: &TypedExpr) -> Result<Option<LinkedLeaf>, Diagnostic> {
        DefinitionLinker::new(self.program, self.links, self.sites).link(expr)
    }

    fn call(
        &mut self,
        (callee, arguments): (&TypedExpr, &[TypedArgument]),
        span: Span,
    ) -> Result<Node, Diagnostic> {
        let span = self.sites.user_call(span);
        let function = Unborrowed::of(&callee.ty);
        let parameters = CallParameters::of(function, arguments);
        if let Some(definition) = self.definition(callee)? {
            let taken = definition.taken(&parameters);
            let arguments = AccessLinker::new(self).arguments(arguments, &taken)?;
            return Ok(definition.called(arguments, span));
        }
        Ok(Node::Call(Box::new(Call {
            callee: Callee::Closure(self.link(callee, function)?),
            arguments: AccessLinker::new(self).arguments(arguments, &parameters)?,
            span,
        })))
    }

    fn propagate(
        &mut self,
        value: &TypedExpr,
        conversion: TryErrorConversion,
    ) -> Result<Node, Diagnostic> {
        let conversion = (self.bodies.last())
            .and_then(|body| {
                ErrorConversions::new(self.program).conversion(conversion, &value.ty, body.result())
            })
            .unwrap_or_else(|| unreachable!("a checked `try` converts its error"));
        let value = Box::new(self.link(value, Unborrowed::of(&value.ty))?);
        Ok(Node::Control(Control::Try(value, conversion)))
    }
}

impl ExpressionLinking for BodyLinker<'_, '_> {
    fn link(&mut self, expr: &TypedExpr, taken: &Type) -> Result<Node, Diagnostic> {
        self.link_at(expr, taken, Position::Inner)
    }

    fn refused(&self, form: UninterpretedForm, span: Span) -> Diagnostic {
        RunProblems::uninterpreted(form, self.sites.reported(span))
    }
}
