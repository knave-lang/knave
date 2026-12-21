use super::DeclaredDefinition;
use crate::syntax::Form;

pub enum TopLevelItem<C> {
    Declared(Box<dyn DeclaredDefinition<C>>),
    Spliced(Vec<Form>),
    NotADefinition,
}
