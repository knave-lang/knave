use super::Expansion;
use crate::requests::{Current, ExpansionContext, Handled};

impl<'s> Handled<Expansion<'s>> for Current {
    fn handle<'a>(self, expansion: &'a mut Expansion<'s>) -> &'a ExpansionContext {
        &expansion.context
    }
}
