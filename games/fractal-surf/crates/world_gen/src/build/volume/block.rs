//! A world's block, typed (`docs/gpu-fields.md`).
//!
//! A world declares what its field reads of a visit as a struct, with
//! [`gpu_block!`]: each field a float, a word, a vector, a lattice frame, or
//! an array of one of them. The macro lays the struct out in the region
//! record's slots (`GpuParams`: 48 floats, 16 words, 12 frames) once, and
//! from that one layout both packs a value into the block and writes the
//! WGSL the world's field reads it with -- an accessor a field:
//!
//! ```wgsl
//! fn julia_radius(r: u32) -> f32                // a value
//! fn julia_constants(r: u32, i: u32) -> vec4<f32> // an array's `i`th
//! const JULIA_GRID: u32                         // a frame's slot
//! ```
//!
//! So a slot can't be read as another: a name the field gets wrong does not
//! compile, and a block too big for the record fails the shader with its
//! name in the error.

use glam::{Quat, Vec2, Vec3, Vec4};

use super::gpu::{FLOATS, FRAMES, GpuFrame, GpuParams, WORDS};

/// Which of the record's slots a value takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// This many floats; `aligned` to a vec4 (read with `param4`).
    Floats {
        count: usize,
        aligned: bool,
    },
    Word,
    Frame,
}

/// How far the layout has come: the next free float, word and frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Cursor {
    floats: usize,
    words: usize,
    frames: usize,
}

impl Cursor {
    /// Slots for `count` values of `kind`, one after another: the first's.
    pub fn take(&mut self, kind: Kind, count: usize) -> usize {
        match kind {
            Kind::Floats { count: n, aligned } => {
                if aligned {
                    self.floats = self.floats.next_multiple_of(4);
                }
                let at = self.floats;
                self.floats += n * count;
                at
            }
            Kind::Word => {
                let at = self.words;
                self.words += count;
                at
            }
            Kind::Frame => {
                let at = self.frames;
                self.frames += count;
                at
            }
        }
    }

    /// Whether everything taken fits the record.
    pub fn fits(&self) -> bool {
        self.floats <= FLOATS && self.words <= WORDS && self.frames <= FRAMES
    }
}

/// A value a block holds in one slot (or a few floats).
pub trait Elem: Copy {
    const KIND: Kind;
    /// Its WGSL type.
    const WGSL: &'static str;
    /// Write it at slot `at`.
    fn put(&self, at: usize, block: &mut GpuParams);
    /// The WGSL that reads it from region `r` at slot `at` (a `u32`
    /// expression).
    fn read(at: &str) -> String;
}

impl Elem for f32 {
    const KIND: Kind = Kind::Floats {
        count: 1,
        aligned: false,
    };
    const WGSL: &'static str = "f32";
    fn put(&self, at: usize, block: &mut GpuParams) {
        if let Some(slot) = block.floats.get_mut(at) {
            *slot = *self;
        }
    }
    fn read(at: &str) -> String {
        format!("param(r, {at})")
    }
}

impl Elem for Vec2 {
    const KIND: Kind = Kind::Floats {
        count: 2,
        aligned: false,
    };
    const WGSL: &'static str = "vec2<f32>";
    fn put(&self, at: usize, block: &mut GpuParams) {
        self.x.put(at, block);
        self.y.put(at + 1, block);
    }
    fn read(at: &str) -> String {
        format!("vec2<f32>(param(r, {at}), param(r, {at} + 1u))")
    }
}

impl Elem for Vec3 {
    const KIND: Kind = Kind::Floats {
        count: 4,
        aligned: true,
    };
    const WGSL: &'static str = "vec3<f32>";
    fn put(&self, at: usize, block: &mut GpuParams) {
        self.extend(0.0).put(at, block);
    }
    fn read(at: &str) -> String {
        format!("param4(r, {at}).xyz")
    }
}

impl Elem for Vec4 {
    const KIND: Kind = Kind::Floats {
        count: 4,
        aligned: true,
    };
    const WGSL: &'static str = "vec4<f32>";
    fn put(&self, at: usize, block: &mut GpuParams) {
        for (k, v) in self.to_array().into_iter().enumerate() {
            v.put(at + k, block);
        }
    }
    fn read(at: &str) -> String {
        format!("param4(r, {at})")
    }
}

/// A quaternion as `quat_rotate` takes it: `(x, y, z, w)`.
impl Elem for Quat {
    const KIND: Kind = Vec4::KIND;
    const WGSL: &'static str = "vec4<f32>";
    fn put(&self, at: usize, block: &mut GpuParams) {
        Vec4::from(*self).put(at, block);
    }
    fn read(at: &str) -> String {
        Vec4::read(at)
    }
}

impl Elem for u32 {
    const KIND: Kind = Kind::Word;
    const WGSL: &'static str = "u32";
    fn put(&self, at: usize, block: &mut GpuParams) {
        if let Some(slot) = block.words.get_mut(at) {
            *slot = *self;
        }
    }
    fn read(at: &str) -> String {
        format!("word(r, {at})")
    }
}

impl Elem for i32 {
    const KIND: Kind = Kind::Word;
    const WGSL: &'static str = "i32";
    fn put(&self, at: usize, block: &mut GpuParams) {
        crate::num::bits32(*self).put(at, block);
    }
    fn read(at: &str) -> String {
        format!("bitcast<i32>(word(r, {at}))")
    }
}

impl Elem for bool {
    const KIND: Kind = Kind::Word;
    const WGSL: &'static str = "bool";
    fn put(&self, at: usize, block: &mut GpuParams) {
        u32::from(*self).put(at, block);
    }
    fn read(at: &str) -> String {
        format!("(word(r, {at}) != 0u)")
    }
}

/// A honeycomb of hyperbolic space (`sdf::Honeycomb`), as `honeycomb_at_slot`
/// in `sdf.wgsl` reads it: seven vec4s.
impl Elem for super::sdf::Honeycomb {
    const KIND: Kind = Kind::Floats {
        count: 28,
        aligned: true,
    };
    const WGSL: &'static str = "Honeycomb";
    fn put(&self, at: usize, block: &mut GpuParams) {
        for (k, v) in self.gpu().into_iter().enumerate() {
            v.put(at + k, block);
        }
    }
    fn read(at: &str) -> String {
        format!("honeycomb_at_slot(r, {at})")
    }
}

/// A lattice the field hashes cells on: its accessor is the frame's slot,
/// for `cell_in(r, k, p)` and the rest.
impl Elem for GpuFrame {
    const KIND: Kind = Kind::Frame;
    const WGSL: &'static str = "u32";
    fn put(&self, at: usize, block: &mut GpuParams) {
        if let Some(slot) = block.frames.get_mut(at) {
            *slot = *self;
        }
    }
    fn read(at: &str) -> String {
        at.to_owned()
    }
}

/// What a block's struct holds: one value, or an array of them.
pub trait Slot {
    /// Pack it at the cursor.
    fn pack(&self, cursor: &mut Cursor, block: &mut GpuParams);
    /// Its accessor, `name` in the world `world`'s block, at the cursor.
    fn wgsl(world: &str, name: &str, cursor: &mut Cursor) -> String;
}

fn stride(kind: Kind) -> usize {
    match kind {
        Kind::Floats { count, .. } => count,
        Kind::Word | Kind::Frame => 1,
    }
}

impl<T: Elem> Slot for T {
    fn pack(&self, cursor: &mut Cursor, block: &mut GpuParams) {
        let at = cursor.take(T::KIND, 1);
        self.put(at, block);
    }

    fn wgsl(world: &str, name: &str, cursor: &mut Cursor) -> String {
        let at = cursor.take(T::KIND, 1);
        if T::KIND == Kind::Frame {
            return format!(
                "const {}_{}: u32 = {at}u;\n",
                world.to_uppercase(),
                name.to_uppercase()
            );
        }
        format!(
            "fn {world}_{name}(r: u32) -> {} {{\n    return {};\n}}\n",
            T::WGSL,
            T::read(&format!("{at}u"))
        )
    }
}

impl<T: Elem, const N: usize> Slot for [T; N] {
    fn pack(&self, cursor: &mut Cursor, block: &mut GpuParams) {
        let at = cursor.take(T::KIND, N);
        for (k, value) in self.iter().enumerate() {
            value.put(at + k * stride(T::KIND), block);
        }
    }

    fn wgsl(world: &str, name: &str, cursor: &mut Cursor) -> String {
        let at = cursor.take(T::KIND, N);
        if T::KIND == Kind::Frame {
            return format!(
                "// The first of {N} frames.\nconst {}_{}: u32 = {at}u;\n",
                world.to_uppercase(),
                name.to_uppercase()
            );
        }
        format!(
            "fn {world}_{name}(r: u32, i: u32) -> {} {{\n    return {};\n}}\n",
            T::WGSL,
            T::read(&format!("{at}u + {}u * i", stride(T::KIND)))
        )
    }
}

/// The end of a block's WGSL: if it does not fit the record, a line that
/// stops the shader compiling, naming the world.
pub fn check(world: &str, cursor: &Cursor) -> String {
    if cursor.fits() {
        String::new()
    } else {
        format!(
            "// {world}'s block holds more than a region's record: {cursor:?}.\n\
             {world}_block_is_too_big_for_the_record;\n"
        )
    }
}

/// Declare a world's block: a struct whose fields are what its WGSL field
/// reads, each named, with `pack` (its `GpuParams`) and `wgsl` (the
/// accessors, prefixed with the world's name).
///
/// ```ignore
/// gpu_block! {
///     /// What Julia's field reads.
///     struct ReefBlock as "julia" {
///         radius: f32,
///         constants: [Vec4; 6],
///         habits: u32,
///         grid: [GpuFrame; 2],
///     }
/// }
/// ```
macro_rules! gpu_block {
    (
        $(#[$meta:meta])*
        $vis:vis struct $name:ident as $world:literal {
            $( $(#[$fmeta:meta])* $field:ident : $ty:ty ),* $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug)]
        $vis struct $name {
            $( $(#[$fmeta])* pub(crate) $field: $ty, )*
        }

        impl $name {
            /// The block, as a region's record holds it.
            pub(crate) fn pack(&self) -> $crate::build::volume::gpu::GpuParams {
                let mut cursor = $crate::build::volume::block::Cursor::default();
                let mut block = $crate::build::volume::gpu::GpuParams::default();
                $( $crate::build::volume::block::Slot::pack(&self.$field, &mut cursor, &mut block); )*
                block
            }

            /// The WGSL accessors of the block.
            pub(crate) fn wgsl() -> String {
                let mut cursor = $crate::build::volume::block::Cursor::default();
                let mut out = format!("// {}'s block (`gpu_block!`).\n", $world);
                $(
                    out.push_str(&<$ty as $crate::build::volume::block::Slot>::wgsl(
                        $world,
                        stringify!($field),
                        &mut cursor,
                    ));
                )*
                out.push_str(&$crate::build::volume::block::check($world, &cursor));
                out
            }
        }
    };
}
pub(crate) use gpu_block;

#[cfg(test)]
mod tests {
    use super::*;

    gpu_block! {
        struct Probe as "probe" {
            radius: f32,
            turn: Quat,
            sizes: [f32; 3],
            constants: [Vec4; 2],
            habits: u32,
            glows: bool,
            grid: [GpuFrame; 2],
            hall: GpuFrame,
        }
    }

    /// The layout packs each value where its accessor reads it.
    #[test]
    fn values_land_where_they_are_read() {
        let probe = Probe {
            radius: 1.5,
            turn: Quat::from_xyzw(0.1, 0.2, 0.3, 0.9),
            sizes: [2.0, 3.0, 4.0],
            constants: [Vec4::splat(5.0), Vec4::splat(6.0)],
            habits: 7,
            glows: true,
            grid: [GpuFrame::default(); 2],
            hall: GpuFrame {
                size: Vec3::splat(9.0),
                ..GpuFrame::default()
            },
        };
        let block = probe.pack();
        assert_eq!(block.floats[0], 1.5);
        // The quaternion is aligned to the next vec4.
        assert_eq!(block.floats[4..8], [0.1, 0.2, 0.3, 0.9]);
        assert_eq!(block.floats[8..11], [2.0, 3.0, 4.0]);
        assert_eq!(block.floats[12], 5.0);
        assert_eq!(block.floats[16], 6.0);
        assert_eq!(block.words[..2], [7, 1]);
        assert_eq!(block.frames[2].size, Vec3::splat(9.0));
        let wgsl = Probe::wgsl();
        assert!(wgsl.contains("fn probe_radius(r: u32) -> f32 {\n    return param(r, 0u);"));
        assert!(wgsl.contains("return param4(r, 4u);"));
        assert!(wgsl.contains("return param(r, 8u + 1u * i);"));
        assert!(wgsl.contains("return param4(r, 12u + 4u * i);"));
        assert!(wgsl.contains("return (word(r, 1u) != 0u);"));
        assert!(wgsl.contains("const PROBE_GRID: u32 = 0u;"));
        assert!(wgsl.contains("const PROBE_HALL: u32 = 2u;"));
        assert!(!wgsl.contains("too_big"));
    }
}
