use super::coerced_reads::CoercedReads;
use super::elided_ties::ElidedTies;
use super::held_borrows::HeldBorrows;
use super::iterated_items::IteratedItems;
use super::let_values::LetValues;
use super::map_lookups::MapLookups;
use super::variable_ties::VariableTies;
use crate::core::BindingId;
use crate::ownership::call_ties::CallTies;
use crate::ownership::result_ties::ResultTies;
use crate::ownership::signature_ties::SignatureTies;
use crate::types::{
    DefinitionTable, PositionTie, TemplateTies, Type, TypedArgument, TypedExpr, TypedExprKind,
    TypedLeaf, TypedProgram,
};

const COLLECTION: usize = 0;

pub struct CertainTies<'p> {
    ties: ResultTies<'p>,
    items: IteratedItems<'p>,
    borrows: HeldBorrows<'p>,
    coerced: CoercedReads<'p>,
    program: &'p TypedProgram,
    lets: &'p LetValues<'p>,
    lookups: MapLookups<'p>,
}

impl<'p> CertainTies<'p> {
    pub fn new(
        program: &'p TypedProgram,
        definitions: &'p DefinitionTable<'p>,
        items: IteratedItems<'p>,
        lets: &'p LetValues<'p>,
    ) -> Self {
        Self {
            ties: ResultTies::new(program),
            items,
            borrows: HeldBorrows::new(program),
            coerced: CoercedReads::new(program, definitions),
            program,
            lets,
            lookups: MapLookups::new(lets),
        }
    }

    fn result_surely_holds_its_ties(&self, callee: &TypedExpr) -> bool {
        let Type::Function(_, parameters, result) = &callee.ty else {
            return false;
        };
        let takes_a_function = parameters
            .iter()
            .any(|parameter| matches!(parameter, Type::Function(..)));
        let keeps_what_it_takes = self.items.exist_in(result)
            || parameters
                .iter()
                .all(|parameter| self.items.borrow_from_the_source(parameter));
        !takes_a_function && keeps_what_it_takes
    }

    fn whole_ties(
        &self,
        callee: &TypedExpr,
        arguments: &[TypedArgument],
        ties: TemplateTies,
    ) -> TemplateTies {
        if let Some((signature, declared)) = self.ties.signature(callee) {
            return self.ties_by_lifetime(&signature, declared, ties)
                | VariableTies::of(self.program, declared, &callee.ty);
        }
        match &callee.ty {
            Type::Function(_, parameters, result) => {
                let whole = ties.keeping(|position, tie| {
                    self.borrows
                        .all_fit_in(result, Self::tied_type(&parameters[position], tie))
                        || self.lookups.take_every_borrow(callee, &arguments[position])
                });
                Self::with_borrow_of_the_collection(callee, &ties, whole)
            }
            _ => ties,
        }
    }

    fn ties_by_lifetime(
        &self,
        signature: &SignatureTies,
        declared: &Type,
        ties: TemplateTies,
    ) -> TemplateTies {
        match signature {
            SignatureTies::Named(positions) => {
                ties.keeping(|position, _| positions.contains(&position))
            }
            SignatureTies::Elided => ties | ElidedTies::of(self.program, declared),
        }
    }

    fn with_borrow_of_the_collection(
        callee: &TypedExpr,
        ties: &TemplateTies,
        whole: TemplateTies,
    ) -> TemplateTies {
        let is_cut = ties.tie_at(COLLECTION) == Some(PositionTie::Lent)
            && whole.tie_at(COLLECTION).is_none();
        if is_cut && MapLookups::lend_from_the_collection(callee) {
            whole.with_outermost(COLLECTION)
        } else {
            whole
        }
    }

    fn may_return_a_borrow(&self, closure: BindingId, called: &Type) -> bool {
        self.lets.value(closure).is_some() || self.program.type_holds_borrow(called)
    }

    fn tied_type(parameter: &Type, tie: PositionTie) -> &Type {
        match (parameter, tie) {
            (Type::Ref(_, inner) | Type::Mut(_, inner), PositionTie::HeldBeneath) => inner,
            _ => parameter,
        }
    }
}

impl CallTies for CertainTies<'_> {
    fn closures_traced_through(&self, callee: &TypedExpr) -> Vec<BindingId> {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(closure))
                if self.may_return_a_borrow(*closure, &callee.ty) =>
            {
                vec![*closure]
            }
            TypedExprKind::Control(control) => (control.tails().into_iter())
                .flat_map(|tail| self.closures_traced_through(tail))
                .collect(),
            _ => Vec::new(),
        }
    }

    fn of(&self, callee: &TypedExpr, arguments: &[TypedArgument]) -> Option<TemplateTies> {
        self.result_surely_holds_its_ties(callee)
            .then(|| self.ties.of(callee, arguments))
            .flatten()
            .map(|ties| self.whole_ties(callee, arguments, ties))
    }

    fn opaque_result_captures(
        &self,
        _callee: &TypedExpr,
        _can_keep_a_closure: &dyn Fn(&Type) -> bool,
    ) -> Vec<usize> {
        Vec::new()
    }

    fn is_built_with_one_lifetime(&self, structure: BindingId) -> bool {
        self.ties.is_built_with_one_lifetime(structure)
    }

    fn part_keeps_every_borrow(&self, part: &Type, whole: &Type) -> bool {
        self.borrows.all_fit_in(part, whole)
    }

    fn layers_coerced_away(&self, read: &TypedExpr) -> usize {
        self.coerced.layers_coerced_away(read)
    }
}
