use super::holdings::Holdings;

pub enum CalleeHoldings {
    Traced(Holdings),
    Untraced(Holdings),
}
