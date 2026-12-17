#[path = "../examples/fixture/mod.rs"]
mod fixture;
use atlas_format::{Block, ConceptId, Inline, Math};
use atlas_text::{
    equation::{Rect, layout},
    page::{Target, Typesetter, View},
};
fn id(t: &str) -> Math {
    Math::Ident(t.into())
}
#[test]
fn fraction_straddles_rule_and_centres_both_children() {
    for display in [false, true] {
        let m = Math::Fraction {
            over: id("a").into(),
            under: id("wide").into(),
        };
        let b = layout(&m, 27.5, display).unwrap();
        let bar = b.rules[0];
        let a = b.leaves[0].rect;
        let d = b.leaves[1].rect;
        assert!(a.y + a.height < bar.y && d.y > bar.y + bar.height);
        for r in [a, d] {
            assert!((r.x + r.width / 2. - bar.x - bar.width / 2.).abs() < 0.001)
        }
    }
}
#[test]
fn superscript_is_raised_and_reduced() {
    let b = layout(
        &Math::Sup {
            base: id("x").into(),
            sup: id("x").into(),
        },
        24.,
        true,
    )
    .unwrap();
    assert!(b.glyphs[1].baseline < b.glyphs[0].baseline && b.glyphs[1].size < b.glyphs[0].size)
}
#[test]
fn row_boxes_disjoint() {
    let b = layout(
        &Math::Row(vec![id("α"), Math::Operator("=".into()), id("R")]),
        22.,
        false,
    )
    .unwrap();
    for pair in b.leaves.windows(2) {
        assert!(pair[0].rect.x + pair[0].rect.width <= pair[1].rect.x)
    }
}
fn leaf_at<'a>(m: &'a Math, p: &[usize]) -> Option<&'a Math> {
    if p.is_empty() {
        return Some(m);
    }
    let (i, rest) = p.split_first()?;
    use Math::*;
    let child = match (m, i) {
        (Row(v), i) => v.get(*i)?,
        (Sup { base, .. } | Sub { base, .. } | SubSup { base, .. } | UnderOver { base, .. }, 0) => {
            base
        }
        (Sup { sup, .. }, 1) | (SubSup { sup, .. }, 2) => sup,
        (Sub { sub, .. } | SubSup { sub, .. }, 1) => sub,
        (Fraction { over, .. }, 0) => over,
        (Fraction { under, .. }, 1) => under,
        (Root { index: Some(i), .. }, 0) => i,
        (Root { body, .. }, 1) => body,
        (UnderOver { under: Some(v), .. }, 1) | (UnderOver { over: Some(v), .. }, 2) => v,
        (Table(rows), i) => {
            let (j, tail) = rest.split_first()?;
            return leaf_at(rows.get(*i)?.get(*j)?, tail);
        }
        _ => return None,
    };
    leaf_at(child, rest)
}
#[test]
fn nernst_leaf_paths_identify_every_symbol() {
    let blocks = fixture::fixture();
    let tree = blocks
        .iter()
        .find_map(|b| {
            if let Block::Equation(e) = b {
                Some(&e.math)
            } else {
                None
            }
        })
        .unwrap();
    let b = layout(tree, 23., true).unwrap();
    let names = b
        .leaves
        .iter()
        .map(|l| {
            let r = l.rect;
            assert!(
                r.width > 0.
                    && r.height > 0.
                    && r.x >= 0.
                    && r.y >= -b.ascent - 0.001
                    && r.x + r.width <= b.width + 0.001
                    && r.y + r.height <= b.descent + 0.001
            );
            match leaf_at(tree, &l.path).unwrap() {
                Math::Ident(s) | Math::Operator(s) | Math::Number(s) => s.as_str(),
                _ => panic!("not a leaf"),
            }
        })
        .collect::<Vec<_>>();
    assert_eq!(
        names,
        ["E", "=", "E", "°", "−", "R", "T", "n", "F", "ln", "Q"]
    )
}
#[test]
fn fixture_has_no_missing_glyphs() {
    let p = Typesetter::default()
        .page(&fixture::fixture(), 600., 1.25)
        .unwrap();
    assert!(p.runs.iter().flat_map(|r| &r.glyphs).all(|g| g.id != 0))
}
#[test]
fn wrap_respects_column() {
    let word = "a".repeat(60);
    let p = Typesetter::default()
        .page(
            &[Block::Paragraph(vec![Inline::Link {
                to: ConceptId(0),
                text: vec![Inline::Text(word)],
            }])],
            290.,
            1.25,
        )
        .unwrap();
    assert!(p.regions.len() > 1);
    assert!(p.regions.iter().all(|(r, _)| r.x + r.width <= 290.01));
}
#[test]
fn link_owns_only_its_words() {
    let p = Typesetter::default()
        .page(
            &[Block::Paragraph(vec![
                Inline::Text("before ".into()),
                Inline::Link {
                    to: ConceptId(7),
                    text: vec![Inline::Text("two words".into())],
                },
                Inline::Text(" after".into()),
            ])],
            140.,
            1.,
        )
        .unwrap();
    let v = View {
        rect: Rect {
            x: 3.,
            y: 2.,
            width: 140.,
            height: 140.,
        },
        scroll: 1.,
        scroll_x: 0.,
    };
    let mut count = 0;
    for run in &p.runs {
        for g in &run.glyphs {
            let at = [3. + g.x + 1., g.baseline];
            if run.color == p.runs[0].color {
                assert_eq!(v.hit(&p, at), None)
            } else {
                assert_eq!(v.hit(&p, at), Some(&Target::Link(ConceptId(7))));
                count += 1
            }
        }
    }
    assert!(count >= 8)
}
#[test]
fn same_input_same_layout() {
    let mut t = Typesetter::default();
    let a = fixture::fixture();
    assert_eq!(
        t.page(&a, 431., 1.375).unwrap(),
        t.page(&a, 431., 1.375).unwrap()
    )
}

#[test]
fn paths_survive_stretching_and_nested_cells() {
    use Math::*;
    let scripts = SubSup {
        base: id("x").into(),
        sub: Number("2".into()).into(),
        sup: id("y").into(),
    };
    let root = Root {
        index: Some(Number("3".into()).into()),
        body: scripts.into(),
    };
    let limit = UnderOver {
        base: Operator("∑".into()).into(),
        under: Some(id("i").into()),
        over: None,
    };
    let table = Table(vec![
        vec![root, limit],
        vec![
            Sub {
                base: id("v").into(),
                sub: id("z").into(),
            },
            Text("test".into()),
        ],
    ]);
    let m = Row(vec![
        Operator("[".into()),
        table,
        Space(0.25),
        Operator("]".into()),
    ]);
    for display in [false, true] {
        let b = layout(&m, 23., display).unwrap();
        let mut paths = std::collections::BTreeSet::new();
        for l in b.leaves {
            assert!(paths.insert(l.path.clone()));
            assert!(matches!(
                leaf_at(&m, &l.path),
                Some(Ident(_) | Number(_) | Operator(_))
            ));
            let r = l.rect;
            assert!(
                r.x >= 0.
                    && r.x + r.width <= b.width + 0.001
                    && r.y >= -b.ascent - 0.001
                    && r.y + r.height <= b.descent + 0.001
            )
        }
        assert_eq!(paths.len(), 10)
    }
}
