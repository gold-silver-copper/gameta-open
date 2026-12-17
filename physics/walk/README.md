# walk

Walking for any game: one `Walker` over the game's `Ground`, and one grid of triangles (`Grid`, one part; `Solid`, the parts there now) for games whose ground and walls are the triangles they draw.

- The walker keeps its feet on the ground found under them (under the middle and the points the feet reach round it), climbs a step as the ground under the feet rises (up to `Body::step`), and drops off ground further below.
- Its body's balls, carried a step over the feet up to its height, are pushed out of walls (`Ground::push`) after each piece of a step shorter than the body is thick.
- Ground steeper than `Body::steepest` is not walked up, and what stands on it slides down its fall line. A jump needs ground to push off from that is not too steep.
- Where a foot may not be set (`Ground::stands`: open water, a cliff's face over it, a building) it does not go, and one already there may walk out. A move it may not make whole is made along x alone or along z alone: it slides along what stops it.
- A push besides its legs (wind) moves it on the ground; standing still it holds against `Body::braced` of it.
- Y is up, metres and seconds, f64: a walker far out on a big map keeps its place to the millimetre. The grid is f32, its triangles' own numbers.

Grounds: `Field` (a heightfield, its normal over a stride), `&Solid` (the triangles), or the game's own.
