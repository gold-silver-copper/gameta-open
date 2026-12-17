// Which scene: one case a scene.

fn map(p: vec3<f32>) -> vec2<f32> {
    switch i32(u.scene) {
        case 1: { return map_01(p); }
        case 2: { return map_02(p); }
        case 3: { return map_03(p); }
        case 4: { return map_04(p); }
        case 5: { return map_05(p); }
        case 6: { return map_06(p); }
        case 7: { return map_07(p); }
        case 8: { return map_08(p); }
        case 9: { return map_09(p); }
        case 10: { return map_10(p); }
        case 11: { return map_11(p); }
        default: { return map_00(p); }
    }
}

fn look() -> Look {
    switch i32(u.scene) {
        case 1: { return look_01(); }
        case 2: { return look_02(); }
        case 3: { return look_03(); }
        case 4: { return look_04(); }
        case 5: { return look_05(); }
        case 6: { return look_06(); }
        case 7: { return look_07(); }
        case 8: { return look_08(); }
        case 9: { return look_09(); }
        case 10: { return look_10(); }
        case 11: { return look_11(); }
        default: { return look_00(); }
    }
}

fn vol(ro: vec3<f32>, rd: vec3<f32>, tmax: f32) -> vec4<f32> {
    switch i32(u.scene) {
        case 1: { return vol_01(ro, rd, tmax); }
        case 2: { return vol_02(ro, rd, tmax); }
        case 3: { return vol_03(ro, rd, tmax); }
        case 4: { return vol_04(ro, rd, tmax); }
        case 5: { return vol_05(ro, rd, tmax); }
        case 6: { return vol_06(ro, rd, tmax); }
        case 7: { return vol_07(ro, rd, tmax); }
        case 8: { return vol_08(ro, rd, tmax); }
        case 9: { return vol_09(ro, rd, tmax); }
        case 10: { return vol_10(ro, rd, tmax); }
        case 11: { return vol_11(ro, rd, tmax); }
        default: { return vol_00(ro, rd, tmax); }
    }
}
