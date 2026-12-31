use super::ExpressionEmitter;
use super::rebound_parameters::ReboundParameters;
use crate::emit::fragment::Code;
use crate::emit::let_annotation::LetAnnotation;
use crate::emit::nested_function::NestedFunction;
use crate::emit::pattern_emission::Prologue;
use crate::emit::tied_let_writer::TiedLetWriter;
use crate::emit::tied_signature::TiedSignature;
use crate::ownership::TailLoop;
use crate::types::{TypedBinder, TypedLambda};

impl TiedLetWriter for ExpressionEmitter<'_> {
    fn annotated_binding(&mut self, binder: &TypedBinder) -> String {
        let name = self.bind_name(binder);
        let annotation = LetAnnotation::new(self.program).written(binder, &self.types());
        let bindings = self.definition_locals.mutable_bindings();
        let mutability = Self::mutability(bindings.contain(binder.binding));
        format!("{mutability}{name}{annotation}")
    }

    fn helper_name(&mut self, binder: &TypedBinder) -> String {
        let closure = self.program.bindings.get(binder.binding).name();
        self.locals.temporary(&TiedSignature::helper_name(closure))
    }

    fn untyped_closure(&mut self, lambda: &TypedLambda) -> Code {
        self.closure_code(lambda, None, Self::bind_untyped_parameter)
    }

    fn nested_function(&mut self, binder: &TypedBinder, lambda: &TypedLambda) -> NestedFunction {
        let name = self.bind_name(binder);
        let tail_loop = std::mem::replace(&mut self.tail_loop, TailLoop::of_closure(lambda));
        let nested_names = self.names.of_nested_function();
        let names = std::mem::replace(&mut self.names, nested_names);
        self.locals.enter();
        let rebound = ReboundParameters::of(lambda, &mut self.definition_locals);
        let parameters = (lambda.params.iter())
            .map(|param| self.bind_untyped_parameter(param))
            .collect();
        let body = self.function_body(&lambda.body);
        let body = Prologue::ahead_of(body, &rebound.prologue(&self.locals));
        self.locals.leave();
        self.tail_loop = tail_loop;
        self.names = names;
        NestedFunction {
            name,
            parameters,
            body,
        }
    }
}
