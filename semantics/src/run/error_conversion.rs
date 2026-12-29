#[derive(Clone, Copy)]
pub enum ErrorConversion {
    Identity,
    Wrapped { variant: usize },
}
