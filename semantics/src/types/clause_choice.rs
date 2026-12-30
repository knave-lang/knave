use std::rc::Rc;

use super::borrowed_index::BorrowedIndex;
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

    pub fn indexes_in_place(&self, callee: &TypedExpr) -> bool {
        self.read_selected_template(callee, false, |template| {
            BorrowedIndex::place(template.text()).is_some()
        })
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
                .templates
                .borrows
                .read_template(callee, absent, |parsed, _| read(parsed)),
        }
    }

    fn callee_clause(&self, callee: &TypedExpr) -> Option<&'p Rc<str>> {
        let TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) = &callee.kind else {
            return None;
        };
        if !self.program.templates.clauses.lists(*binding) {
            return None;
        }
        let definition = ProgramDefinitions::new(self.program).find(*binding)?;
        self.selected_clause(definition, &callee.ty)
    }

    fn selected_clause(
        &self,
        definition: &TypedDefinition,
        instantiated: &Type,
    ) -> Option<&'p Rc<str>> {
        let chooser = definition.scheme.clause_chooser()?;
        let binder =
            SchemeBindings::new(&definition.scheme).of_parameter(instantiated, chooser.id)?;
        let parameter = self.decided(binder);
        let implements = |bound: &Bound| self.satisfies(bound, &parameter);
        self.program
            .templates
            .clauses
            .chosen(definition.binding, &parameter, &implements)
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
