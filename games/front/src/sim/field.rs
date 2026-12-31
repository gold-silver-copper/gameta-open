//! A value for every cell of the land. Reading outside it gives the default,
//! so a bad index is a quiet nothing and never a panic.

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Field<T>(pub Vec<T>);

impl<T: Copy + Default> Field<T> {
    pub fn new(n: usize, value: T) -> Field<T> {
        Field(vec![value; n])
    }

    #[inline]
    pub fn at(&self, i: usize) -> T {
        self.0.get(i).copied().unwrap_or_default()
    }

    #[inline]
    pub fn set(&mut self, i: usize, value: T) {
        if let Some(v) = self.0.get_mut(i) {
            *v = value;
        }
    }

    #[inline]
    pub fn change(&mut self, i: usize, with: impl FnOnce(T) -> T) {
        if let Some(v) = self.0.get_mut(i) {
            *v = with(*v);
        }
    }

    pub fn fill(&mut self, value: T) {
        self.0.fill(value);
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Field<f32> {
    #[inline]
    pub fn add(&mut self, i: usize, more: f32) {
        self.change(i, |v| v + more);
    }
}
