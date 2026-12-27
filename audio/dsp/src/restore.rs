//! Putting a block back exactly as it was made, in place: what a node's
//! reset does on the audio thread, so it allocates and frees nothing.
//!
//! A type that holds memory (a delay line, a pool) is restored field by
//! field from a copy kept as it was made ([`restored!`] restores every
//! field); a plain value is copied ([`restore_copy!`]). Containers restore
//! what they hold in place: a `Vec` keeps its memory and takes made's
//! length (cut back, or filled out within the room it was made with).

use std::num::{NonZeroU32, NonZeroU64};

/// Put back as `made` is, allocating nothing.
pub trait Restore {
    fn restore(&mut self, made: &Self);
}

/// [`Restore`] for types that are plain values (`Copy`): copied whole.
#[macro_export]
macro_rules! restore_copy {
    ($($t:ty),* $(,)?) => {$(
        impl $crate::Restore for $t {
            #[inline]
            fn restore(&mut self, made: &Self) {
                *self = *made;
            }
        }
    )*};
}

/// Declare a struct and restore every field in place. A new field must
/// implement [`Restore`] too. Put the struct's docs and derives inside.
#[macro_export]
macro_rules! restored {
    ($(#[$attr:meta])* $vis:vis struct $name:ident {
        $($(#[$doc:meta])* $fv:vis $field:ident: $ty:ty),* $(,)?
    }) => {
        $(#[$attr])*
        $vis struct $name {
            $($(#[$doc])* $fv $field: $ty,)*
        }

        impl $crate::Restore for $name {
            fn restore(&mut self, made: &Self) {
                $($crate::Restore::restore(&mut self.$field, &made.$field);)*
            }
        }
    };
}

/// [`Restore`] for a struct, field by field (every field named: the
/// pattern makes a forgotten one a compile error).
#[macro_export]
macro_rules! restore_fields {
    ($t:ident { $($f:ident),* $(,)? }) => {
        impl $crate::Restore for $t {
            fn restore(&mut self, made: &Self) {
                let $t { $($f),* } = made;
                $( $crate::Restore::restore(&mut self.$f, $f); )*
            }
        }
    };
}

restore_copy!(
    f32, f64, u8, u16, u32, u64, usize, i8, i16, i32, i64, isize, bool, char, NonZeroU32,
    NonZeroU64
);

impl<T: Restore, const N: usize> Restore for [T; N] {
    fn restore(&mut self, made: &Self) {
        for (x, m) in self.iter_mut().zip(made) {
            x.restore(m);
        }
    }
}

impl<T: Restore + Clone> Restore for Vec<T> {
    /// Each element in place, and as long as `made`: cut back (which frees
    /// nothing), or filled out from it. A block whose list grows (what
    /// sounds now) is made with room for all of it, so filling out takes
    /// none.
    fn restore(&mut self, made: &Self) {
        self.truncate(made.len());
        for (x, m) in self.iter_mut().zip(made) {
            x.restore(m);
        }
        if let Some(rest) = made.get(self.len()..) {
            self.extend_from_slice(rest);
        }
    }
}

impl<T: Restore> Restore for Box<[T]> {
    fn restore(&mut self, made: &Self) {
        for (x, m) in self.iter_mut().zip(made.iter()) {
            x.restore(m);
        }
    }
}

impl<T: Restore + ?Sized> Restore for Box<T> {
    fn restore(&mut self, made: &Self) {
        (**self).restore(made);
    }
}

impl<T: Restore + Clone> Restore for Option<T> {
    /// What it holds in place; where one holds something and the other not
    /// (a part made lazily, which no node path does), made's copy.
    fn restore(&mut self, made: &Self) {
        match (self.as_mut(), made) {
            (Some(x), Some(m)) => x.restore(m),
            (None, None) => {}
            _ => *self = made.clone(),
        }
    }
}

impl<A: Restore, B: Restore> Restore for (A, B) {
    fn restore(&mut self, made: &Self) {
        self.0.restore(&made.0);
        self.1.restore(&made.1);
    }
}

impl<A: Restore, B: Restore, C: Restore> Restore for (A, B, C) {
    fn restore(&mut self, made: &Self) {
        self.0.restore(&made.0);
        self.1.restore(&made.1);
        self.2.restore(&made.2);
    }
}

impl<T: ?Sized> Restore for std::sync::Arc<T> {
    /// Shared and never changed after it is made: nothing to put back.
    fn restore(&mut self, _made: &Self) {}
}

impl<T: ?Sized> Restore for &'static T {
    /// Static data: nothing to put back.
    fn restore(&mut self, made: &Self) {
        *self = *made;
    }
}

impl<A: Restore, B: Restore, C: Restore, D: Restore, E: Restore> Restore for (A, B, C, D, E) {
    fn restore(&mut self, made: &Self) {
        self.0.restore(&made.0);
        self.1.restore(&made.1);
        self.2.restore(&made.2);
        self.3.restore(&made.3);
        self.4.restore(&made.4);
    }
}
