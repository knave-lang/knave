#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Copying {
    #[default]
    Copies,
    Undecided,
    Moves,
}
