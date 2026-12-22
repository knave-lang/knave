use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::field_read_use::FieldReadUse;
use super::needs_ownership_problems::{
    LentText, MacroFieldRead, NeedsOwnershipProblems, PlaceRead,
};
use super::owning_parameters::{OwningParameter, OwningParameters};
use super::place_text::PlaceText;
use crate::core::{BindingId, PrimitiveType};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::{
    Borrow, PassedCall, Pipelines, Type, TypedArgument, TypedAssignment, TypedExpr, TypedExprKind,
    TypedLeaf, TypedProgram, TypedStructExpr,
};

#[derive(Clone, Copy)]
enum PassingSite<'e> {
    Call(&'e TypedExpr),
    Assignment(&'e TypedAssignment),
    Recur { function: BindingId, span: Span },
}

#[derive(Clone, Copy)]
struct PassedValue<'e> {
    position: usize,
    value: &'e TypedExpr,
}

#[derive(Clone, Copy)]
struct EnclosingFunction<'t> {
    binding: BindingId,
    parameters: &'t [Type],
}

pub struct CalleeParameters<'a> {
    pub types: &'a FxHashMap<BindingId, Vec<Type>>,
    pub owners: &'a OwningParameters<'a>,
}

impl PassingSite<'_> {
    fn span(&self) -> Option<Span> {
        match self {
            PassingSite::Call(callee) => Some(callee.span),
            PassingSite::Assignment(assignment) => Some(assignment.template.span),
            PassingSite::Recur { .. } => None,
        }
    }

    fn is_written_beside(&self, value: &TypedExpr) -> bool {
        let written = match self {
            PassingSite::Call(callee) => callee.span,
            PassingSite::Assignment(assignment) => assignment.template.span,
            PassingSite::Recur { span, .. } => *span,
        };
        !value.span.contains(written)
    }
}

pub struct OwnershipNeeds<'a> {
    program: &'a TypedProgram,
    callees: &'a CalleeParameters<'a>,
    pipelines: Pipelines<'a>,
    diagnostics: Vec<Diagnostic>,
}

impl<'a> OwnershipNeeds<'a> {
    pub fn new(
        program: &'a TypedProgram,
        callees: &'a CalleeParameters<'a>,
        pipelines: Pipelines<'a>,
    ) -> Self {
        Self {
            program,
            callees,
            pipelines,
            diagnostics: Vec::new(),
        }
    }

    pub fn check(mut self, binding: BindingId, value: &TypedExpr) -> Vec<Diagnostic> {
        let current = (self.callees.types.get(&binding)).map(|parameters| EnclosingFunction {
            binding,
            parameters,
        });
        match &value.kind {
            TypedExprKind::Fn(_) => value
                .children()
                .into_iter()
                .for_each(|child| self.value(child, current)),
            _ => self.value(value, current),
        }
        self.diagnostics
    }

    fn value(&mut self, expr: &TypedExpr, current: Option<EnclosingFunction<'_>>) {
        match &expr.kind {
            TypedExprKind::Assign(assignment) => self.check_assignment(assignment),
            _ if let Some(PassedCall { callee, arguments }) = PassedCall::of(expr) => {
                self.check_arguments(callee, arguments)
            }
            TypedExprKind::Recur(arguments) => self.check_recur(expr.span, arguments, current),
            _ => {}
        }
        let child_current = match expr.kind {
            TypedExprKind::Fn(_) => None,
            _ => current,
        };
        for child in expr.children() {
            self.value(child, child_current);
        }
    }

    fn check_arguments(&mut self, callee: &TypedExpr, arguments: &[TypedArgument]) {
        let parameters = self.parameters(callee);
        self.check_with_parameters(PassingSite::Call(callee), arguments, &parameters);
    }

    fn check_assignment(&mut self, assignment: &TypedAssignment) {
        let parameters = self.parameters(&assignment.template);
        let site = PassingSite::Assignment(assignment);
        self.check_with_parameters(site, &assignment.arguments, &parameters);
    }

    fn check_recur(
        &mut self,
        span: Span,
        arguments: &[TypedArgument],
        current: Option<EnclosingFunction<'_>>,
    ) {
        if let Some(EnclosingFunction {
            binding,
            parameters,
        }) = current
        {
            let site = PassingSite::Recur {
                function: binding,
                span,
            };
            self.check_with_parameters(site, arguments, parameters);
        }
    }

    fn check_with_parameters(
        &mut self,
        site: PassingSite<'_>,
        arguments: &[TypedArgument],
        parameters: &[Type],
    ) {
        for (position, argument) in arguments.iter().enumerate() {
            let owns = parameters
                .get(position)
                .is_some_and(|parameter| !parameter.is_reference());
            if argument.borrow == Borrow::Passthrough && owns {
                let diagnostic = self.needs_ownership(
                    site,
                    PassedValue {
                        position,
                        value: &argument.value,
                    },
                );
                self.diagnostics.push(diagnostic);
            }
        }
    }

    fn needs_ownership(&self, site: PassingSite<'_>, passed: PassedValue<'_>) -> Diagnostic {
        let value = passed.value;
        if self.pipelines.is_pipeline(value.ty.referent()) {
            return NeedsOwnershipProblems::needs_pipeline_ownership(value.span);
        }
        if let Some(read) = self.macro_field_read(site, value) {
            let diagnostic = NeedsOwnershipProblems::macro_field_needs_ownership(&read);
            let owner =
                Self::is_text(value.ty.referent()).then(|| self.owner(site, passed.position));
            return NeedsOwnershipProblems::with_owner(diagnostic, owner.flatten().as_ref());
        }
        if Self::is_text(value.ty.referent()) {
            return NeedsOwnershipProblems::needs_owned_text(&self.lent_text(site, passed));
        }
        NeedsOwnershipProblems::needs_ownership(value.span)
    }

    fn lent_text(&self, site: PassingSite<'_>, passed: PassedValue<'_>) -> LentText<'a> {
        let PassedValue { position, value } = passed;
        let written = site.is_written_beside(value).then_some(value.span);
        LentText {
            span: value.span,
            written,
            read: written.and_then(|_| self.place_read(value)),
            owner: self.owner(site, position),
        }
    }

    fn is_text(ty: &Type) -> bool {
        matches!(
            ty,
            Type::Primitive(PrimitiveType::String | PrimitiveType::Str)
        )
    }

    fn place_read(&self, value: &TypedExpr) -> Option<PlaceRead<'a>> {
        let place = value.field_place()?;
        let bindings = &self.program.bindings;
        Some(PlaceRead {
            written: place.written(bindings),
            field_owner: (place.reads_field()).then(|| bindings.get(place.root).name()),
        })
    }

    fn owner(&self, site: PassingSite<'_>, position: usize) -> Option<OwningParameter<'a>> {
        let owners = self.callees.owners;
        match site {
            PassingSite::Call(callee) => owners.of_callee(callee, position),
            PassingSite::Assignment(_) => None,
            PassingSite::Recur { function, .. } => owners.of_function(function, position),
        }
    }

    fn macro_field_read(
        &self,
        site: PassingSite<'_>,
        value: &TypedExpr,
    ) -> Option<MacroFieldRead<'a>> {
        let TypedExprKind::Struct(TypedStructExpr::Field(_, label)) = &value.kind else {
            return None;
        };
        site.span().filter(|span| *span != value.span)?;
        let macro_name = self.program.macro_field_reads.get(&value.span)?;
        Some(MacroFieldRead {
            macro_name: Rc::clone(macro_name),
            field: Rc::clone(&label.name),
            field_span: label.span,
            field_type: self.program.pasted_type(value.ty.referent()),
            used: self.field_read_use(site),
        })
    }

    fn field_read_use(&self, site: PassingSite<'_>) -> FieldReadUse<'a> {
        let named =
            |binding: Option<BindingId>| binding.map(|it| self.program.bindings.get(it).name());
        match site {
            PassingSite::Call(callee) => {
                named(Self::function_of(callee)).map_or(FieldReadUse::Unnamed, FieldReadUse::Call)
            }
            PassingSite::Assignment(assignment) => (PlaceText::new(&self.program.bindings))
                .assigned(assignment)
                .map_or(FieldReadUse::UnwrittenAssignment, FieldReadUse::Assignment),
            PassingSite::Recur { .. } => FieldReadUse::Unnamed,
        }
    }

    fn function_of(callee: &TypedExpr) -> Option<BindingId> {
        match callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function) | TypedLeaf::Local(function)) => {
                Some(function)
            }
            _ => None,
        }
    }

    fn parameters(&self, callee: &TypedExpr) -> Vec<Type> {
        if let TypedExprKind::Leaf(TypedLeaf::Global(function) | TypedLeaf::Local(function)) =
            callee.kind
            && let Some(parameters) = self.callees.types.get(&function)
        {
            return parameters.clone();
        }
        match &callee.ty {
            Type::Function(_, parameters, _) => parameters.clone(),
            _ => Vec::new(),
        }
    }
}
