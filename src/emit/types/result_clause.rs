use crate::types::Type;

pub(in crate::emit) struct ResultClause;

impl ResultClause {
    pub(in crate::emit) fn of(result: &Type, show: impl FnOnce(&Type) -> String) -> String {
        if *result == Type::unit() {
            String::new()
        } else {
            format!(" -> {}", show(result))
        }
    }
}
