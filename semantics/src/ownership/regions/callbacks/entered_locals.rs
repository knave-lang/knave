use crate::ownership::bound_locals::{BoundLocal, BoundLocals};
use crate::types::owners::BuiltParts;
use crate::types::{TypedBlock, TypedExpr, TypedLambda};

pub struct EnteredLocals<'w, 'p, 'e> {
    parts: &'w BuiltParts<'p>,
    entered: Vec<(&'e TypedBlock, BoundLocals<'w, 'p, 'e>)>,
}

impl<'w, 'p, 'e> EnteredLocals<'w, 'p, 'e> {
    pub fn new(parts: &'w BuiltParts<'p>) -> Self {
        Self {
            parts,
            entered: Vec::new(),
        }
    }

    pub fn enter(&mut self, function: &'e TypedLambda) {
        if !self.has_entered(&function.body) {
            let locals = BoundLocals::in_body(&function.body, self.parts);
            self.entered.push((&function.body, locals));
        }
    }

    fn has_entered(&self, body: &TypedBlock) -> bool {
        (self.entered.iter()).any(|(entered, _)| std::ptr::eq(*entered, body))
    }

    pub fn of(&self, name: &TypedExpr) -> Option<BoundLocal<'e>> {
        (self.entered.iter()).find_map(|(_, locals)| locals.of(name))
    }
}
