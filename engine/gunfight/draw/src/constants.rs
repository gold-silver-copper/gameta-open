// The numbers the bricks shader shares with the renderer: one source, read
// by `build.rs` (each given to the shader as `constants::NAME`) and by the
// renderer itself. The shader holds none of them.

/// Where the look's tables begin in their words (the shader's `T_*`): the
/// palette's 48 sRGB colours, their 48 linear RGB triples (`T_PAL_LIN`),
/// the 48×6×2 pre-dimmed unseen sRGB colours (`T_UNSEEN`), the 48×6×2
/// pre-shaded seen matte sRGB colours (`T_SEEN`), then `MATERIAL_WORDS` a
/// material (as many as a voxel can name), 16 words a ground's recipe (8 of
/// them), then the ground's matter's materials.
pub const PALETTE_LEN: u32 = 48;
pub const T_PAL_LIN: u32 = PALETTE_LEN;
pub const T_UNSEEN: u32 = T_PAL_LIN + PALETTE_LEN * 3;
pub const T_SEEN: u32 = T_UNSEEN + PALETTE_LEN * 12;
pub const T_MATERIALS: u32 = T_SEEN + PALETTE_LEN * 12;
pub const MATERIAL_WORDS: u32 = 16;
/// The most materials a voxel names (the engine's `Materials::MOST`; the
/// renderer checks the two agree as it compiles).
pub const MOST_MATERIALS: u32 = 255;
pub const T_GROUNDS: u32 = T_MATERIALS + MATERIAL_WORDS * MOST_MATERIALS;
pub const T_GROUND: u32 = T_GROUNDS + 16 * 8;
/// The words an owner of the still voxels has (the shader's `ow`).
pub const OWNER_WORDS: u32 = 9;
/// A chunk column record's fixed words: where its sky's shares begin, and
/// its voxel columns' heights.
pub const R_SKY: u32 = 14;
pub const R_VTOP: u32 = 16;
/// A moving voxel's entry's mark that it is toned as a still voxel is (its
/// material and tone in the entry's low bytes).
pub const THING: u32 = 1 << 31;
