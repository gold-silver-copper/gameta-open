// Five cohesive worlds uniting Ogham, Newgrange, Shan Shui, Kintsugi,
// Galdr, Futhark, and Tserkva into one GPU path-traced sanctuary.

struct Mat {
    base: vec3<f32>,
    rough: f32,
    metal: f32,
    emit: vec3<f32>,
    n: vec3<f32>,
    kind: i32, // 0 opaque, 1 water, 2 dispersive flint glass, 3 amber/ice crystal
};

fn scene_id() -> i32 {
    return i32(u.scene.x + 0.5);
}

// Triangular prism SDF (equilateral cross-section in XZ, height 2*hy along Y).
fn sd_prism(p: vec3<f32>, r: f32, hy: f32) -> f32 {
    let q = abs(p);
    let tri = max(q.z - r * 0.5, max(q.x * 0.8660254 + p.z * 0.5, -p.z) - r * 0.5);
    return max(tri, q.y - hy);
}

// Kintsugi fracture gap (0 = intact/mended, >0 = hovering Voronoi shards).
fn kintsugi_gap() -> f32 {
    let ov = u.scene.z;
    if (ov > -0.5) {
        if (ov < 0.5) { return 0.0; }
        if (ov < 1.5) { return 0.24; }
        return 0.015;
    }
    return u.anim.x;
}

// Kintsugi molten gold front (-1.2 below -> +1.2 above vessel).
fn kintsugi_front() -> f32 {
    let ov = u.scene.z;
    if (ov > -0.5) {
        if (ov < 0.5) { return -1.5; }
        if (ov < 1.5) { return -0.15; }
        return 1.35;
    }
    return u.anim.y;
}

// ---------------------------------------------------------------- scene SDFs

// Scene 0: Mist & Ogham (Shan Shui mirror lake + mossy Ogham standing stones + Futhark stele)
fn map_s0(p: vec3<f32>) -> vec2<f32> {
    var d = vec2<f32>(p.y, 1.0); // Mirror lake at y = 0.

    // Rocky mossy island mound beneath the standing stones.
    let island_r = length(p.xz - vec2<f32>(0.0, -0.5));
    let island_h = 0.42 - 0.022 * island_r * island_r + 0.14 * fbm(p * 0.75 + vec3<f32>(2.1, 0.0, 1.3));
    d = un(d, vec2<f32>(p.y - island_h, 2.0));

    // Ring of 5 mossy granite Ogham standing stones notched along their front vertical arris.
    for (var i = 0; i < 5; i++) {
        let fi = f32(i);
        let ang = (fi - 2.0) * 0.54 + 0.06 * sin(fi * 2.3);
        let rad = 3.15 + 0.35 * cos(fi * 1.9);
        let pos = vec3<f32>(sin(ang) * rad, 0.0, -0.5 - cos(ang) * rad);
        var q = p - pos;
        let yaw = -ang + 0.42;
        let xz = rot2(q.xz, yaw);
        q = vec3<f32>(xz.x, q.y, xz.y);
        let h = 2.45 + 0.48 * sin(fi * 1.7 + 0.8);
        let taper = 1.0 - 0.14 * sat(q.y / h);
        let rough = 0.03 * fbm(q * 2.4 + vec3<f32>(fi * 5.0));
        let stone = sd_rbox(q - vec3<f32>(0.0, h * 0.5, 0.0), vec3<f32>(0.34 * taper, h * 0.5, 0.28 * taper), 0.04) + rough;
        d = un(d, vec2<f32>(stone, 2.0));
    }

    // Central carved obsidian Futhark & Vegvisir stele emerging from the mirror water.
    let sp = p - vec3<f32>(0.0, 1.48, -0.5);
    let stele = sd_rbox(sp, vec3<f32>(0.62, 1.48, 0.18), 0.05) + 0.012 * fbm(sp * 3.8);
    d = un(d, vec2<f32>(stele, 4.0));

    // Distant rocky karst islets rising directly out of the mirror lake.
    for (var j = 0; j < 3; j++) {
        let fj = f32(j);
        let ix = (fj - 1.0) * 11.5 + sin(fj * 4.1) * 2.2;
        let iz = -18.0 - fj * 4.5;
        let kr = length(p.xz - vec2<f32>(ix, iz));
        let kh = (6.5 + fj * 2.4) * exp(-kr * kr * 0.055) + 0.45 * fbm(p * 0.35);
        d = un(d, vec2<f32>((p.y - kh) * 0.65, 2.0));
    }
    return d;
}

// Scene 1: The Timber Shrine (Carpathian Tserkva over Shan Shui lake + floating Vegvisir disc)
fn map_s1(p: vec3<f32>) -> vec2<f32> {
    var d = vec2<f32>(p.y, 1.0); // Mirror lake.

    // Craggy promontory under the wooden sanctuary.
    let prom_r = length((p.xz - vec2<f32>(0.0, -3.4)) * vec2<f32>(0.68, 1.0));
    let prom_h = 1.05 * exp(-prom_r * prom_r * 0.075) - 0.12 + 0.16 * fbm(p * 0.65);
    d = un(d, vec2<f32>(p.y - prom_h, 2.0));

    // Three-tiered nail-less Carpathian tserkva on the crag.
    let tp = p - vec3<f32>(0.0, 0.92, -3.6);
    let txz = rot2(tp.xz, 0.12);
    let church = sd_tserkva(vec3<f32>(txz.x, tp.y, txz.y));
    d = un(d, church);

    // Floating obsidian-and-gold Vegvisir compass disc hovering above the forecourt water.
    let bob = 0.08 * sin(u.scene.y * 0.85);
    var dp = p - vec3<f32>(0.0, 1.45 + bob, 1.65);
    let rxz = rot2(dp.xz, u.scene.y * 0.16);
    dp = vec3<f32>(rxz.x, dp.y, rxz.y);
    let disc = sd_disc_z(dp, 0.92, 0.09, 0.025);
    let rim = length(vec2<f32>(length(dp.xy) - 0.92, dp.z)) - 0.045;
    d = un(d, vec2<f32>(disc, 4.0));
    d = un(d, vec2<f32>(rim, 3.0));

    // Pair of flanking Ogham sentinel stones along the shoreline.
    for (var s = -1; s <= 1; s += 2) {
        let fs = f32(s);
        let q = p - vec3<f32>(fs * 3.85, 1.2, 0.25);
        let st = sd_rbox(q, vec3<f32>(0.32, 1.35, 0.28), 0.05) + 0.025 * fbm(q * 2.5);
        d = un(d, vec2<f32>(st, 2.0));
    }
    return d;
}

// Scene 2: Solstice Chamber (Newgrange corbelled dry-stone tomb + triple spirals + 3 Bifrost flint prisms)
fn map_s2(p: vec3<f32>) -> vec2<f32> {
    // Corbelled stone chamber & passage (positive inside -> negate for standard exterior SDF? Wait:
    // sd_newgrange_chamber is POSITIVE inside the empty air, so `d > 0` in air, `d < 0` inside rock!).
    var wall = sd_newgrange_chamber(p);
    if (wall < 0.25) {
        let a = select(p.x, p.z, abs(p.x) > abs(p.z) || p.z > 2.85);
        let course = max(0.0, floor((p.y - 2.0) / 0.34) + 1.0);
        let seam = abs(fract(a / 1.55 + 0.5 + 0.37 * course) - 0.5);
        let bed = abs(fract((p.y - 2.0) / 0.34 + 0.5) - 0.5);
        let gap = min(0.5 - seam, select(1.0, bed * 0.28, p.y > 1.9));
        let mortar = 0.022 * (1.0 - smoothstep(0.0, 0.04, gap));
        let chip = (0.022 * (fbm(p * 5.2) - 0.5) + mortar) * (1.0 - smoothstep(0.10, 0.25, wall));
        wall = wall + chip;
    }
    var d = vec2<f32>(wall, 2.0);

    // Low dark basalt altar plinth beneath the solstice beam.
    let altar = sd_rbox(p - vec3<f32>(0.0, 0.42, -0.35), vec3<f32>(1.45, 0.42, 0.62), 0.04);
    d = un(d, vec2<f32>(altar, 4.0));

    // Three dense Cauchy flint crystal prisms catching the roof-box solstice beam.
    for (var i = 0; i < 3; i++) {
        let fi = f32(i) - 1.0;
        let pp = p - vec3<f32>(fi * 0.82, 1.24, -0.35);
        let pxz = rot2(pp.xz, fi * 0.28 + 0.14 * sin(u.scene.y * 0.25 + fi));
        let pr = sd_prism(vec3<f32>(pxz.x, pp.y, pxz.y), 0.34, 0.40);
        d = un(d, vec2<f32>(pr, 5.0));
        // Gold prism base ring.
        let base_ring = sd_cyl_y(p - vec3<f32>(fi * 0.82, 0.84, -0.35), 0.25, 0.035);
        d = un(d, vec2<f32>(base_ring, 3.0));
    }

    // Gilded carved timber ridge beams high in the corbelled vault (Tserkva touch).
    for (var b = -1; b <= 1; b += 2) {
        let beam = sd_box(p - vec3<f32>(f32(b) * 1.6, 2.35, -0.5), vec3<f32>(0.14, 0.14, 2.6));
        d = un(d, vec2<f32>(beam, 6.0));
    }
    return d;
}

// Scene 3: Kintsugi Heart (Voronoi-fractured raku/obsidian Aegishjalmur vessel + molten 24k gold + ice/amber crystals in timber nave)
fn map_s3(p: vec3<f32>) -> vec2<f32> {
    // Timber sanctuary floor + octagonal oak columns + ceiling beams.
    var d = vec2<f32>(p.y, 6.0);
    // Circular dark basalt hearth/altar dais in the centre.
    let dais = sd_cyl_y(p - vec3<f32>(0.0, 0.16, 0.0), 1.65, 0.16);
    d = un(d, vec2<f32>(dais, 4.0));
    let rim = length(vec2<f32>(length(p.xz) - 1.65, p.y - 0.31)) - 0.035;
    d = un(d, vec2<f32>(rim, 3.0));

    // Timber nave colonnade (6 carved cedar posts in a ring around the altar).
    for (var i = 0; i < 6; i++) {
        let ang = f32(i) * TAU / 6.0 + 0.52;
        let cp = p - vec3<f32>(cos(ang) * 4.4, 2.4, sin(ang) * 4.4);
        let col = sd_cyl_y(cp, 0.28 + 0.014 * sin(cp.y * 16.0), 2.5);
        d = un(d, vec2<f32>(col, 6.0));
    }
    // Enclosing dark timber walls + ceiling slab pierced by a circular oculus skylight
    // so direct sunlight strikes the hovering Kintsugi gold seams & orbiting crystals.
    let wall_shell = max(6.2 - max(abs(p.x), abs(p.z)), p.y - 5.68);
    let ceil_slab = max(abs(p.y - 5.50) - 0.18, 2.35 - length(p.xz));
    d = un(d, vec2<f32>(min(wall_shell, ceil_slab), 6.0));
    let oculus_ring = length(vec2<f32>(length(p.xz) - 2.35, p.y - 5.32)) - 0.08;
    d = un(d, vec2<f32>(oculus_ring, 3.0));

    // Hero Voronoi-fractured Kintsugi raku vessel hovering above the altar.
    let gap = kintsugi_gap();
    let bob = 0.05 * sin(u.scene.y * 1.1);
    var vp = p - vec3<f32>(0.0, 1.38 + bob, 0.0);
    let vxz = rot2(vp.xz, u.scene.y * 0.24);
    vp = vec3<f32>(vxz.x, vp.y, vxz.y);
    let bnd = length(vp) - 1.35;
    var vessel_d = bnd + 0.1;
    if (bnd < 0.25) {
        if (gap <= 0.002) {
            vessel_d = sd_raku_bowl(vp);
        } else {
            let fv = kintsugi_voronoi(vp);
            vessel_d = max(sd_raku_bowl(vp - gap * fv.xyz), 0.30 * gap - fv.w);
        }
    }
    d = un(d, vec2<f32>(vessel_d, 7.0));

    // Orbiting Beer-Lambert translucent glacier-ice & amber rune crystals (Futhark).
    for (var c = 0; c < 4; c++) {
        let fc = f32(c);
        let ang = fc * PI * 0.5 + u.scene.y * 0.22;
        let cy = 1.35 + 0.32 * sin(u.scene.y * 0.7 + fc * 1.6);
        var cp = p - vec3<f32>(cos(ang) * 1.95, cy, sin(ang) * 1.95);
        let cxz = rot2(cp.xz, -ang + u.scene.y * 0.3);
        cp = vec3<f32>(cxz.x, cp.y, cxz.y);
        let hex_c = max(sd_hex(cp.xz, 0.16), abs(cp.y) - 0.42);
        d = un(d, vec2<f32>(hex_c, 8.0));
    }
    return d;
}

// Scene 4: Eclipse Sanctuary (ALL SEVEN UNIFIED over mirror lake under eclipse & aurora)
fn map_s4(p: vec3<f32>) -> vec2<f32> {
    var d = vec2<f32>(p.y, 1.0); // Mirror lake reflecting eclipse, aurora & gold seams.

    // Stepped Newgrange-style stone mound rising out of the mirror lake.
    let mr = length(p.xz - vec2<f32>(0.0, -5.8));
    let mound = p.y - (1.85 * exp(-mr * mr * 0.032) - 0.08 + 0.12 * fbm(p * 0.7));
    d = un(d, vec2<f32>(mound, 2.0));

    // Three-tiered Carpathian wooden tserkva crowning the stone sanctuary mound.
    let tp = p - vec3<f32>(0.0, 1.65, -5.8);
    let church = sd_tserkva(tp);
    d = un(d, church);

    // Ring of glowing Ogham & Futhark monoliths flanking the sanctuary shoreline.
    for (var i = 0; i < 6; i++) {
        let fi = f32(i);
        let ang = (fi - 2.5) * 0.48;
        let rad = 5.4;
        let pos = vec3<f32>(sin(ang) * rad, 0.0, -5.0 + cos(ang) * rad);
        var q = p - pos;
        let qxz = rot2(q.xz, -ang);
        q = vec3<f32>(qxz.x, q.y, qxz.y);
        let h = 2.35 + 0.35 * sin(fi * 2.1);
        let st = sd_rbox(q - vec3<f32>(0.0, h * 0.5, 0.0), vec3<f32>(0.30, h * 0.5, 0.24), 0.04) + 0.02 * fbm(q * 2.6);
        d = un(d, vec2<f32>(st, 2.0));
    }

    // Foreground hero: giant Kintsugi-veined obsidian monolith rising from the mirror lake.
    let mp = p - vec3<f32>(0.0, 1.45, 0.9);
    let m_bnd = length(mp) - 2.1;
    var mono = m_bnd + 0.1;
    if (m_bnd < 0.3) {
        let base_m = sd_rbox(mp, vec3<f32>(0.68, 1.55, 0.36), 0.06);
        let gap = 0.025 * (0.5 + 0.5 * sin(u.scene.y * 0.4));
        let fv = kintsugi_voronoi(mp * 0.65);
        mono = max(base_m, 0.14 * gap - fv.w * 1.4);
    }
    d = un(d, vec2<f32>(mono, 7.0));

    // Twin golden-rimmed flint prisms standing in the shallow water beside the monolith.
    for (var side = -1; side <= 1; side += 2) {
        let pp = p - vec3<f32>(f32(side) * 2.1, 0.72, 0.75);
        let pr = sd_prism(pp, 0.42, 0.72);
        d = un(d, vec2<f32>(pr, 5.0));
    }
    return d;
}

fn map(p: vec3<f32>) -> vec2<f32> {
    let s = scene_id();
    if (s == 0) { return map_s0(p); }
    if (s == 1) { return map_s1(p); }
    if (s == 2) { return map_s2(p); }
    if (s == 3) { return map_s3(p); }
    return map_s4(p);
}

// ---------------------------------------------------------------- materials

fn material(p: vec3<f32>, mid: f32, n: vec3<f32>) -> Mat {
    var m: Mat;
    m.base = vec3<f32>(0.25);
    m.rough = 0.6;
    m.metal = 0.0;
    m.emit = vec3<f32>(0.0);
    m.n = n;
    m.kind = 0;

    let id = i32(mid + 0.5);
    let s = scene_id();
    let t = u.scene.y;
    let kick = u.scene.w;

    // 1: Fresnel mirror-lake water.
    if (id == 1) {
        m.base = vec3<f32>(0.015, 0.028, 0.042);
        m.rough = 0.02;
        m.kind = 1;
        return m;
    }

    // 5: Cauchy dispersive flint glass prisms.
    if (id == 5) {
        m.base = vec3<f32>(0.97, 0.985, 1.0);
        m.rough = 0.015;
        m.kind = 2;
        return m;
    }

    // 8: Beer-Lambert glacier ice / amber rune crystals (Futhark).
    if (id == 8) {
        m.base = vec3<f32>(0.92, 0.78, 0.48);
        m.rough = 0.06;
        m.kind = 3;
        return m;
    }

    // 3: Burnished 24k gold (sun-crosses, prism rings, Vegvisir rim).
    if (id == 3) {
        let grain = fbm(p * 14.0);
        m.base = vec3<f32>(1.0, 0.74, 0.28) * (0.9 + 0.14 * grain);
        m.rough = 0.15 + 0.06 * grain;
        m.metal = 1.0;
        return m;
    }

    // 6: Carpathian cedar timber & shingled roofs (Tserkva).
    if (id == 6) {
        let grain = fbm(vec3<f32>(p.x * 16.0, p.y * 4.5, p.z * 16.0));
        let log_seam = smoothstep(0.92, 1.0, abs(sin(p.y * 14.0)));
        let roof = smoothstep(0.45, 0.8, n.y);
        let cedar = mix(vec3<f32>(0.24, 0.13, 0.065), vec3<f32>(0.11, 0.065, 0.042), roof);
        m.base = cedar * (0.72 + 0.48 * grain) * (1.0 - 0.55 * log_seam);
        m.rough = 0.52 + 0.25 * grain;
        // Subtle warm gilded trim on nave timber in Scene 3.
        if (s == 3 && p.y > 0.05 && p.y < 0.22 && length(p.xz) < 4.7) {
            m.base = mix(m.base, vec3<f32>(0.78, 0.56, 0.18), 0.35);
            m.metal = 0.3;
        }
        return m;
    }

    // 4: Carved obsidian / basalt stele & Vegvisir disc (Galdr + Futhark).
    if (id == 4) {
        let g = fbm(p * 11.0);
        m.base = vec3<f32>(0.032, 0.036, 0.044) * (0.78 + 0.44 * g);
        m.rough = 0.18 + 0.14 * g;
        m.metal = 0.12;
        if (s == 0) {
            // Central Elder Futhark stele with glowing forge-ember runes.
            let uv = vec2<f32>(p.x / 0.56, (p.y - 1.48) / 1.15);
            if (abs(uv.x) < 1.0 && abs(uv.y) < 1.0 && abs(n.z) > 0.5) {
                let d_rune = glyph(L_FUTHARK, uv);
                let groove = 1.0 - smoothstep(0.0, 0.028, d_rune);
                let rim_g = exp(-max(d_rune, 0.0) * 32.0);
                let fire = mix(vec3<f32>(1.0, 0.46, 0.09), vec3<f32>(1.0, 0.78, 0.26), 0.5 + 0.5 * sin(p.y * 3.0 - t * 2.2));
                m.base = mix(m.base, vec3<f32>(0.98, 0.72, 0.24), groove * 0.8);
                m.metal = mix(m.metal, 0.95, groove);
                m.emit = fire * (groove * 4.5 + rim_g * 0.8) * u.glow.x * (0.85 + 0.4 * kick);
            }
        } else if (s == 1) {
            // Floating obsidian Vegvisir disc igniting in molten gold.
            let bob = 0.08 * sin(t * 0.85);
            var dp = p - vec3<f32>(0.0, 1.45 + bob, 1.65);
            let rxz = rot2(dp.xz, t * 0.16);
            dp = vec3<f32>(rxz.x, dp.y, rxz.y);
            let uv = dp.xy / 0.82;
            if (length(uv) < 1.02) {
                let d_stave = glyph(L_VEGVISIR, uv);
                let ch = 1.0 - smoothstep(-0.005, 0.022, d_stave);
                m.base = mix(m.base, vec3<f32>(1.0, 0.75, 0.25), ch);
                m.metal = mix(m.metal, 1.0, ch);
                m.rough = mix(m.rough, 0.12, ch);
                m.emit = vec3<f32>(1.0, 0.56, 0.12) * ch * 6.5 * u.glow.x * (0.85 + 0.45 * kick);
            }
        }
        return m;
    }

    // 7: 3D Voronoi Kintsugi matte-black raku vessel & finale monolith!
    if (id == 7) {
        var lp = p;
        if (s == 3) {
            let bob = 0.05 * sin(t * 1.1);
            lp = p - vec3<f32>(0.0, 1.38 + bob, 0.0);
            let vxz = rot2(lp.xz, t * 0.24);
            lp = vec3<f32>(vxz.x, lp.y, vxz.y);
        } else {
            lp = (p - vec3<f32>(0.0, 1.45, 0.9)) * 0.65;
        }
        let fv = kintsugi_voronoi(lp);
        let front = kintsugi_front();
        let flow = lp.y + 0.14 * sin(4.2 * lp.x + 2.4 * lp.z) - front;
        let seam_w = select(0.019, 0.025, s == 4);
        let seam = (1.0 - smoothstep(seam_w * 0.45, seam_w, fv.w)) * (1.0 - smoothstep(-0.06, 0.04, flow));
        let heat = exp(-max(fv.w, 0.0) * 58.0 - abs(flow) * 6.5);
        let grit = fbm(lp * 28.0);

        // Matte black raku ceramic body with subtle Aegishjalmur etching on front face.
        var raku = vec3<f32>(0.028, 0.029, 0.034) * (0.72 + 0.52 * grit);
        var gold_mask = seam;
        if (s == 4 && abs(n.z) > 0.55) {
            let uv = vec2<f32>(lp.x / 0.42, lp.y / 0.82);
            if (abs(uv.x) < 1.0 && abs(uv.y) < 1.0) {
                let d_ae = glyph(L_AEGIS, uv);
                let ae_ch = 1.0 - smoothstep(0.0, 0.025, d_ae);
                gold_mask = max(gold_mask, ae_ch * 0.95);
            }
        }
        let gold24 = vec3<f32>(1.0, 0.72, 0.20);
        m.base = mix(raku, gold24, gold_mask);
        m.rough = mix(0.42 + 0.18 * grit, 0.09, gold_mask);
        m.metal = mix(0.08, 1.0, gold_mask);
        let molten = vec3<f32>(1.0, 0.58, 0.11);
        m.emit = molten * (gold_mask * (1.1 + 4.8 * exp(-abs(flow) * 3.5)) + heat * 6.5) * u.glow.y * (0.85 + 0.5 * kick);
        return m;
    }

    // 2: Weathered mossy granite / Ogham monoliths / Newgrange corbelled dry-stone!
    let grit = fbm(p * 7.5);
    let moss_n = fbm(p * 2.2) + grit * 0.32 + n.y * 0.35;
    let granite = vec3<f32>(0.21, 0.23, 0.26) * (0.74 + 0.52 * grit);
    let moss = vec3<f32>(0.08, 0.145, 0.048) * (0.75 + 0.5 * grit);

    if (s == 2) {
        // Newgrange corbelled dry-stone chamber with carved triple-spiral kerbstones!
        let rock = mix(vec3<f32>(0.26, 0.22, 0.18), vec3<f32>(0.42, 0.39, 0.35), 0.35 + 0.65 * grit);
        let course = smoothstep(0.92, 1.0, abs(sin(p.y * 9.5)));
        m.base = rock * (1.0 - 0.38 * course);
        m.rough = 0.72 + 0.2 * grit;
        // Backstone & side kerbstones carved with Newgrange triple spirals (L_TRISKELE).
        if (p.y > 0.15 && p.y < 2.15 && p.z < 2.2) {
            let uv_b = vec2<f32>(p.x / 1.12, (p.y - 1.12) / 0.92);
            let uv_s = vec2<f32>((p.z + 0.4) / 1.15, (p.y - 1.08) / 0.85);
            let is_back = abs(n.z) > 0.65 && p.z < -2.2 && abs(uv_b.x) < 1.0 && abs(uv_b.y) < 1.0;
            let is_side = abs(n.x) > 0.65 && abs(uv_s.x) < 1.0 && abs(uv_s.y) < 1.0;
            if (is_back || is_side) {
                let d_tri = glyph(L_TRISKELE, select(uv_s, uv_b, is_back));
                let groove = 1.0 - smoothstep(-0.004, 0.026, d_tri);
                m.base = mix(m.base, vec3<f32>(0.88, 0.66, 0.22), groove * 0.7);
                m.metal = mix(m.metal, 0.85, groove);
                m.rough = mix(m.rough, 0.22, groove);
                let dawn = u.anim.x;
                m.emit = vec3<f32>(1.0, 0.62, 0.15) * groove * (0.25 + 1.8 * dawn) * u.glow.x;
            }
        }
        return m;
    }

    // Outdoor granite + emerald Atlantic moss + glowing Ogham arris strokes!
    m.base = mix(granite, moss, smoothstep(0.32, 0.62, moss_n));
    m.rough = 0.68 + 0.22 * grit;
    if ((s == 0 || s == 4) && p.y > 0.35 && p.y < 2.85 && abs(n.y) < 0.45) {
        // Project Ogham notch glyphs cleanly onto each standing stone's front face.
        let fx = fract(atan2(p.x, -(p.z + 0.5)) * 1.85 + 0.5) * 2.0 - 1.0;
        let fy = clamp((p.y - 1.45) / 1.08, -1.0, 1.0);
        if (abs(fx) < 0.72 && length(p.xz - vec2<f32>(0.0, -0.5)) > 1.8 && length(p.xz) < 8.5) {
            let d_og = glyph(L_OGHAM, vec2<f32>(fx * 1.15, fy));
            let cut = 1.0 - smoothstep(-0.005, 0.028, d_og);
            let halo = exp(-max(d_og, 0.0) * 24.0);
            let emerald_gold = mix(vec3<f32>(0.10, 1.0, 0.58), vec3<f32>(1.0, 0.68, 0.14), 0.5 + 0.5 * sin(p.y * 2.2 - t * 1.8));
            m.emit = emerald_gold * (cut * 4.2 + halo * 0.55) * u.glow.x * (0.85 + 0.45 * kick);
        }
    }
    return m;
}
