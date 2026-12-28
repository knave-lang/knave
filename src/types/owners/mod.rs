mod built_parts;
mod lending_expression;
mod lent_locals;
mod loan;
mod moving_owners;
mod plain_drop;
mod temporary_scope;

pub use built_parts::BuiltParts;
pub use lending_expression::LendingExpression;
pub use lent_locals::LentLocals;
pub use loan::Loan;
pub use moving_owners::{MovingOwner, MovingOwners, PassingCaller, UseKind};
pub use plain_drop::PlainDrop;
pub use temporary_scope::TemporaryScope;
