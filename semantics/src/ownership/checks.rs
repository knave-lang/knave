use std::rc::Rc;

use super::callee_parameters::CalleeParameters;
use super::field_read_use::FieldReadUse;
use super::lent_text::LentText;
use super::lent_text_origin::LentTextOrigin;
use super::named_callee::NamedCallee;
use super::needs_ownership_problems::{MacroFieldRead, NeedsOwnershipProblems};
use super::owning_parameter::OwningParameter;
use super::place_read::PlaceRead;
use super::place_text::PlaceText;
use super::written_functions::WrittenFunctions;
use crate::core::{BindingId, PrimitiveType};
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::source::Span;
use crate::types::{
    Borrow, PassedCall, Pipelines, ProgramDefinitions, SuggestedType, Type, TypeDisplay,
    TypedArgument, TypedAssignment, TypedExpr, TypedExprKind, TypedProgram, TypedStructExpr,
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

impl PassingSite<'_> {
    fn span(&self) -> Span {
        match self {
            PassingSite::Call(callee) => callee.span,
            PassingSite::Assignment(assignment) => assignment.template.span,
            PassingSite::Recur { span, .. } => *span,
        }
    }

    fn takes_value_the_user_wrote(&self, value: &TypedExpr) -> bool {
        !value.span.contains(self.span())
    }
}

pub struct OwnershipNeeds<'a> {
    program: &'a TypedProgram,
    callees: &'a CalleeParameters<'a>,
    pipelines: Pipelines<'a>,
    diagnostics: Diagnostics,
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
            diagnostics: Diagnostics::default(),
        }
    }

    pub fn check(mut self) -> Diagnostics {
        for definition in ProgramDefinitions::new(self.program).judged() {
            self.definition(definition.binding, &definition.value);
        }
        self.diagnostics
    }

    fn definition(&mut self, binding: BindingId, value: &TypedExpr) {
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
        let origin = if site.takes_value_the_user_wrote(value) {
            LentTextOrigin::User(self.place_read(value))
        } else {
            LentTextOrigin::Macro
        };
        LentText {
            span: value.span,
            origin,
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
        PlaceRead::of(value, &self.program.bindings)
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
        if matches!(site, PassingSite::Recur { .. }) || site.span() == value.span {
            return None;
        }
        let macro_name = self.program.macros.field_reader(value.span)?;
        Some(MacroFieldRead {
            macro_name: Rc::clone(macro_name),
            field: Rc::clone(&label.name),
            field_span: label.span,
            field_type: self.suggested(value.ty.referent()),
            used: self.field_read_use(site),
        })
    }

    fn suggested(&self, ty: &Type) -> SuggestedType {
        let program = self.program;
        let display = TypeDisplay::of_declarations(
            &program.bindings,
            &program.generics,
            &program.declarations,
        );
        SuggestedType::of(&display, ty)
    }

    fn field_read_use(&self, site: PassingSite<'_>) -> FieldReadUse<'a> {
        let functions = WrittenFunctions::new(self.program);
        match site {
            PassingSite::Call(callee) => NamedCallee::of(callee)
                .and_then(|function| functions.name(function))
                .map_or(FieldReadUse::Unnamed, FieldReadUse::Call),
            PassingSite::Assignment(assignment) => (PlaceText::new(&self.program.bindings))
                .assigned(assignment)
                .map_or(FieldReadUse::UnwrittenAssignment, FieldReadUse::Assignment),
            PassingSite::Recur { .. } => FieldReadUse::Unnamed,
        }
    }

    fn parameters(&self, callee: &TypedExpr) -> Vec<Type> {
        let settled = callee.ty.parameters().unwrap_or_default();
        (self.passed_parameters(callee).iter().enumerate())
            .map(|(position, passed)| match settled.get(position) {
                Some(settled) if settled.is_reference() && Self::is_text(settled.referent()) => {
                    settled.clone()
                }
                _ => passed.clone(),
            })
            .collect()
    }

    fn passed_parameters(&self, callee: &TypedExpr) -> Vec<Type> {
        if let Some(function) = NamedCallee::of(callee)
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
