use std::rc::Rc;

use super::literal_primitives::LiteralPrimitives;
use super::program_definitions::ProgramDefinitions;
use super::scheme_bindings::SchemeBindings;
use super::ty::{Bound, GenericId, Type};
use super::typed::{TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};
use crate::core::{ParsedTemplate, RustTemplate};
use crate::types::GenericAnswer;

pub struct ClauseChoice<'p> {
    program: &'p TypedProgram,
}

impl<'p> ClauseChoice<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn for_call(
        &self,
        template: &Rc<RustTemplate>,
        definition: &TypedDefinition,
        instantiated: &Type,
    ) -> Rc<RustTemplate> {
        match self.selected_clause(definition, instantiated) {
            Some(clause) => Rc::new(RustTemplate {
                template: Rc::clone(clause),
                ..RustTemplate::clone(template)
            }),
            None => Rc::clone(template),
        }
    }

    pub fn read_selected_template<T>(
        &self,
        callee: &TypedExpr,
        absent: T,
        read: impl Fn(&ParsedTemplate) -> T,
    ) -> T {
        match self
            .callee_clause(callee)
            .and_then(|clause| ParsedTemplate::parse(clause).ok())
        {
            Some(parsed) => read(&parsed),
            None => self
                .program
                .template_borrows
                .read_template(callee, absent, |parsed, _| read(parsed)),
        }
    }

    pub fn read_possible_templates<T>(
        &self,
        callee: &TypedExpr,
        open_read: &Type,
        read: impl Fn(&ParsedTemplate) -> T,
    ) -> Vec<T> {
        let clauses = (self.definition_waiting_for(open_read, callee).into_iter())
            .flat_map(|definition| self.program.template_clauses.texts(definition.binding))
            .filter_map(|clause| ParsedTemplate::parse(clause).ok())
            .map(|clause| read(&clause));
        (self.read_selected_template(callee, None, |parsed| Some(read(parsed))))
            .into_iter()
            .chain(clauses)
            .collect()
    }

    fn definition_waiting_for(
        &self,
        open_read: &Type,
        callee: &TypedExpr,
    ) -> Option<&'p TypedDefinition> {
        let definition = self.definition_with_clauses(callee)?;
        let chooser = self.chooser_type(definition, &callee.ty)?;
        Self::share_a_generic(&chooser, open_read).then_some(definition)
    }

    fn share_a_generic(chooser: &Type, open_read: &Type) -> bool {
        match chooser {
            Type::Generic(generic) => open_read.mentions(*generic),
            _ => (chooser.parts().into_iter()).any(|part| Self::share_a_generic(part, open_read)),
        }
    }

    fn callee_clause(&self, callee: &TypedExpr) -> Option<&'p Rc<str>> {
        self.selected_clause(self.definition_with_clauses(callee)?, &callee.ty)
    }

    fn definition_with_clauses(&self, callee: &TypedExpr) -> Option<&'p TypedDefinition> {
        let TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) = &callee.kind else {
            return None;
        };
        if !self.program.template_clauses.lists(*binding) {
            return None;
        }
        ProgramDefinitions::new(self.program).find(*binding)
    }

    fn selected_clause(
        &self,
        definition: &TypedDefinition,
        instantiated: &Type,
    ) -> Option<&'p Rc<str>> {
        let parameter = self.chooser_type(definition, instantiated)?;
        let implements = |bound: &Bound| self.satisfies(bound, &parameter);
        self.program
            .template_clauses
            .chosen(definition.binding, &parameter, &implements)
    }

    fn chooser_type(&self, definition: &TypedDefinition, instantiated: &Type) -> Option<Type> {
        let chooser = definition.scheme.clause_chooser()?;
        let bindings = SchemeBindings::new(&definition.scheme);
        let binder = bindings.of_parameter(instantiated, chooser.id)?;
        Some(self.decided(binder))
    }

    fn decided(&self, binder: Type) -> Type {
        LiteralPrimitives::new(self.program)
            .primitive(&binder)
            .map_or(binder, Type::Primitive)
    }

    fn satisfies(&self, bound: &Bound, parameter: &Type) -> bool {
        let traits = self.program.declarations.traits().table();
        traits.satisfies(
            bound,
            parameter,
            &GenericAnswer::new(|generic, required| self.declares(generic, required)),
        )
    }

    fn declares(&self, generic: GenericId, required: &Bound) -> bool {
        let traits = self.program.declarations.traits().table();
        self.program.generics.get(&generic).is_some_and(|param| {
            param
                .bounds
                .iter()
                .any(|declared| traits.implies(declared, required, generic))
        })
    }
}
