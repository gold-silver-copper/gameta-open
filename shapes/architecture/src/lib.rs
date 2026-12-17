//! Buildings in lot-local metres.

// The internal kinds tests also use Cathedra's town and renderer. Run them
// in that binary; tests here exercise the public API from tests/.
#[cfg(not(test))]
pub mod kinds;
pub mod solid;
pub mod walk;
