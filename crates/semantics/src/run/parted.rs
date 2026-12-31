pub trait Parted: Clone {
    fn part_ref(&self, part: usize) -> &Self;
    fn part_mut(&mut self, part: usize) -> &mut Self;
}
