//! Staves on a 6 × 10 grid, y up. Each pen lift starts a new polyline.
const ROW: [(&str, &[&[i8]]); 24] = [
    ("FEHU", &[&[-3, -5, -3, 5], &[-3, 0, 3, 4], &[-3, -3, 3, 1]]),
    ("URUZ", &[&[-3, -5, -3, 5, 3, 2, 3, -5]]),
    ("THURISAZ", &[&[-3, -5, -3, 5], &[-3, 3, 3, 0, -3, -3]]),
    ("ANSUZ", &[&[-3, -5, -3, 5, 3, 1], &[-3, 1, 3, -3]]),
    ("RAIDO", &[&[-3, -5, -3, 5, 3, 2, -3, 0, 3, -5]]),
    ("KENAZ", &[&[3, 5, -3, 0, 3, -5]]),
    ("GEBO", &[&[-3, -5, 3, 5], &[-3, 5, 3, -5]]),
    ("WUNJO", &[&[-3, -5, -3, 5, 3, 2, -3, -1]]),
    (
        "HAGALAZ",
        &[&[-3, -5, -3, 5], &[3, -5, 3, 5], &[-3, 2, 3, -2]],
    ),
    ("NAUTHIZ", &[&[0, -5, 0, 5], &[-3, 2, 3, -2]]),
    ("ISA", &[&[0, -5, 0, 5]]),
    ("JERA", &[&[-3, 5, 1, 2, -3, -1], &[3, 1, -1, -2, 3, -5]]),
    ("EIHWAZ", &[&[-3, -2, 0, -5, 0, 5, 3, 2]]),
    ("PERTHRO", &[&[3, 5, 0, 2, -3, 5, -3, -5, 0, -2, 3, -5]]),
    ("ALGIZ", &[&[0, -5, 0, 5], &[-3, 4, 0, 0, 3, 4]]),
    ("SOWILO", &[&[3, 5, -2, 0, 2, 0, -3, -5]]),
    ("TIWAZ", &[&[0, -5, 0, 5], &[-3, 2, 0, 5, 3, 2]]),
    ("BERKANO", &[&[-3, -5, -3, 5, 3, 2, -3, 0, 3, -2, -3, -5]]),
    ("EHWAZ", &[&[-3, -5, -3, 5, 0, 1, 3, 5, 3, -5]]),
    ("MANNAZ", &[&[-3, -5, -3, 5, 3, -1], &[3, -5, 3, 5, -3, -1]]),
    ("LAGUZ", &[&[-3, -5, -3, 5, 3, 1]]),
    ("INGWAZ", &[&[0, 4, 3, 0, 0, -4, -3, 0, 0, 4]]),
    ("DAGAZ", &[&[-3, -5, -3, 5, 3, -5, 3, 5, -3, -5]]),
    ("OTHALA", &[&[-3, -5, 3, 1, 0, 5, -3, 1, 3, -5]]),
];
pub fn name(i: usize) -> &'static str {
    ROW.get(i).map_or("", |r| r.0)
}
// One vec4 header followed by up to five segments. The same table drives
// distance evaluation and next-event sampling along the luminous strokes.
pub fn strokes() -> Vec<[[f32; 4]; 6]> {
    ROW.iter()
        .map(|(_, paths)| {
            let mut block = [[0.; 4]; 6];
            let mut count = 0;
            for (slot, w) in block
                .iter_mut()
                .skip(1)
                .zip(paths.iter().flat_map(|path| path.windows(4).step_by(2)))
            {
                for (x, v) in slot.iter_mut().zip(w) {
                    *x = f32::from(*v) / 5.;
                }
                count += 1;
            }
            block[0][0] = count as f32;
            block
        })
        .collect()
}
#[test]
fn complete_staves() {
    let row = strokes();
    assert_eq!(row.len(), 24);
    for (i, b) in row.iter().enumerate() {
        let n = b[0][0] as usize;
        assert_eq!(n, ROW[i].1.iter().map(|p| p.len() / 2 - 1).sum::<usize>());
        assert!(n > 0 && !row[..i].contains(b));
        for s in &b[1..=n] {
            assert!(s.iter().all(|x| x.abs() <= 1.));
            assert_ne!(s[..2], s[2..]);
        }
    }
}
