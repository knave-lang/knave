use super::enclosing_definition::EnclosingDefinition;
use super::used_places::UsedPlaces;
use crate::ownership::closure_results::ClosureResults;
use crate::ownership::definition_moves::DefinitionMoves;
use crate::ownership::move_rules::MoveRules;
use crate::ownership::moved_values::MovedValues;
use crate::ownership::subtree::Subtree;
use crate::types::owners::MovingOwners;
use crate::types::{
    ArgumentUsage, CopyRules, DefinitionTable, Destructors, InstantiationReport, PassedCall,
    TypedExpr, TypedExprKind, TypedLeaf,
};

pub(super) struct ArgumentMoves<'a> {
    enclosing: EnclosingDefinition<'a>,
    call: PassedCall<'a>,
}

impl<'a> ArgumentMoves<'a> {
    pub(super) fn of(enclosing: EnclosingDefinition<'a>, call: PassedCall<'a>) -> Self {
        Self { enclosing, call }
    }

    pub(super) fn take_a_place_of(&self, moving: usize, used_by: usize) -> bool {
        let user = &self.call.arguments[used_by].value;
        self.reads_an_owned_local_of(moving, user) && self.moves_a_place_of(moving, user)
    }

    fn reads_an_owned_local_of(&self, position: usize, user: &TypedExpr) -> bool {
        let program = self.enclosing.program;
        let copy = CopyRules::new(&program.declarations, &program.generics);
        (Subtree::of(&self.call.arguments[position].value).into_iter()).any(|read| {
            matches!(read.kind, TypedExprKind::Leaf(TypedLeaf::Local(local))
                if user.mentions_local(local) && !copy.is_copy(&read.ty))
        })
    }

    fn moves_a_place_of(&self, position: usize, user: &TypedExpr) -> bool {
        UsedPlaces::of(user).are_moved_in(&self.moved_by(position))
    }

    fn moved_by(&self, position: usize) -> MovedValues {
        let EnclosingDefinition { program, value } = self.enclosing;
        let argument = &self.call.arguments[position];
        let usage =
            ArgumentUsage::new(&program.template_borrows).of(self.call.callee, position, argument);
        let definitions = DefinitionTable::of(program);
        let destroyed = Destructors::new(program.declarations.traits()).types();
        let instantiations = InstantiationReport::default();
        let moving_owners = MovingOwners::new(&instantiations, program);
        let rules = MoveRules::new(program, &destroyed, &moving_owners);
        DefinitionMoves::new(ClosureResults::new(program, &definitions), rules).moved_by(
            &argument.value,
            usage,
            value,
        )
    }
}
