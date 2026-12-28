//! How loud the catalogue's rows are made: each has a level of its own on a strip (dB), in
//! the book of rows ([`super::sounds`]), so that the rows of a role sound about as loud as
//! each other through the desk: measured once on each row's tour phrase and set to bring it
//! to the same loudness; the catalogue's law holds each role's spread.

/// The loudness every row's tour phrase is brought near (LUFS, through a
/// strip and the master).
pub const TARGET: f32 = -20.0;
