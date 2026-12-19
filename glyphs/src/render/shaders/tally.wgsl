// Counts and lists shared by the passes that make glyphs.

struct Anchor {
    // x in the low half, y in the high half.
    pixel: u32,
    // Where the glyph's middle is from the pixel's top left corner.
    offset: u32,
    seed: u32,
    // How visible it is, and the surface's turn on screen.
    fade_and_turn: u32,
}

const KINDS = 64u;
// As in `glyph_maker.rs`.
const PORTRAIT_CAPACITY = 65536u;

struct Tally {
    anchors: atomic<u32>,
    glyphs: atomic<u32>,
    portrait_glyphs: atomic<u32>,
    kinds: array<atomic<u32>, KINDS>,
    starts: array<u32, KINDS>,
    taken: array<atomic<u32>, KINDS>,
}

@group(2) @binding(0) var<storage, read_write> tally: Tally;
@group(2) @binding(1) var<storage, read_write> anchors: array<Anchor>;
@group(2) @binding(2) var<storage, read_write> sorted: array<u32>;
