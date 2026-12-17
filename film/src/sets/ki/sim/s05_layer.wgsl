// One convolutional layer (s05.rs fills in the $ names): CI channels in,
// CO out, a KxK kernel, stride 2, zero padding P, ReLU. The input is
// (R >> SI) square at IN, the output (R >> SO) square at OUT (both in st).

@compute @workgroup_size(8, 8, 1)
fn fwd$L(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let r = u32(cfg[0]);
    let ni = r >> $SIu;
    let no = r >> $SOu;
    if (id.x >= no || id.y >= no || id.z >= $COu) { return; }
    let o = id.z;
    var s = wt[$Bu + o];
    for (var c = 0u; c < $CIu; c++) {
        let ib = $INu + c * ni * ni;
        let wb = $Wu + (o * $CIu + c) * $KKu;
        for (var ky = 0u; ky < $Ku; ky++) {
            let y = i32(id.y * 2u + ky) - $P;
            if (y < 0 || y >= i32(ni)) { continue; }
            for (var kx = 0u; kx < $Ku; kx++) {
                let x = i32(id.x * 2u + kx) - $P;
                if (x < 0 || x >= i32(ni)) { continue; }
                s += wt[wb + ky * $Ku + kx] * st[ib + u32(y) * ni + u32(x)];
            }
        }
    }
    let v = max(s, 0.0);
    st[$OUTu + o * no * no + id.y * no + id.x] = v;
    if (cfg[3] > 0.5) {
        atomicAdd(&acc[$CHu + o], u32(min(v, 1e3) * 64.0));
        $OBJ
    }
}

// The gradient by this layer's input (by its pre-activation, below a ReLU):
// the transposed convolution of the gradient by its own pre-activation.
@compute @workgroup_size(8, 8, 1)
fn bk$L(@builtin(global_invocation_id) id: vec3<u32>) {
    touch();
    let r = u32(cfg[0]);
    let ni = r >> $SIu;
    let no = r >> $SOu;
    if (id.x >= ni || id.y >= ni || id.z >= $CIu) { return; }
    let c = id.z;
    let iv = st[$INu + c * ni * ni + id.y * ni + id.x];
    var s = 0.0;
    if ($MASK == 0 || iv > 0.0) {
        for (var ky = 0u; ky < $Ku; ky++) {
            let ty = i32(id.y) + $P - i32(ky);
            if (ty < 0 || (ty & 1) != 0 || u32(ty) / 2u >= no) { continue; }
            let oy = u32(ty) / 2u;
            for (var kx = 0u; kx < $Ku; kx++) {
                let tx = i32(id.x) + $P - i32(kx);
                if (tx < 0 || (tx & 1) != 0 || u32(tx) / 2u >= no) { continue; }
                let ox = u32(tx) / 2u;
                for (var o = 0u; o < $COu; o++) {
                    s += gr[$GOUTu + o * no * no + oy * no + ox] * wt[$Wu + (o * $CIu + c) * $KKu + ky * $Ku + kx];
                }
            }
        }
        s += $EXTRA;
    }
    gr[$GINu + c * ni * ni + id.y * ni + id.x] = s;
}
