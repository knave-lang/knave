use crate::emit::plan::EmitPlan;
use crate::emit::temporary_search::TemporarySearch;
use crate::types::{TypedExpr, TypedProgram};

pub struct LentTemporary<'e> {
    temporary: &'e TypedExpr,
    way: Vec<&'e TypedExpr>,
}

impl<'e> LentTemporary<'e> {
    pub fn all_in(value: &'e TypedExpr, program: &TypedProgram, plan: &EmitPlan) -> Vec<Self> {
        let value = value.let_block_value().unwrap_or(value);
        let lifts = TemporarySearch::new(program, plan).bound_lifts(value);
        (lifts.iter())
            .map(|lift| {
                let way = lift.position().path(value);
                let temporary = lift.temporary(way[way.len() - 1]);
                Self { temporary, way }
            })
            .collect()
    }

    pub fn temporary(&self) -> &'e TypedExpr {
        self.temporary
    }

    pub fn way(&self) -> &[&'e TypedExpr] {
        &self.way
    }
}
