use atlas_format::{Block, ConceptId, Equation, Inline, Math};
fn id(t: &str) -> Math {
    Math::Ident(t.into())
}
fn op(t: &str) -> Math {
    Math::Operator(t.into())
}
fn num(t: &str) -> Math {
    Math::Number(t.into())
}
fn frac(a: Math, b: Math) -> Math {
    Math::Fraction {
        over: a.into(),
        under: b.into(),
    }
}
fn eq(m: Math) -> Equation {
    Equation {
        math: m,
        plain: String::new(),
    }
}
fn text(t: &str) -> Inline {
    Inline::Text(t.into())
}
pub fn fixture() -> Vec<Block> {
    use Math::Row;
    let nernst = Row(vec![
        id("E"),
        op("="),
        Math::Sup {
            base: id("E").into(),
            sup: op("°").into(),
        },
        op("−"),
        frac(Row(vec![id("R"), id("T")]), Row(vec![id("n"), id("F")])),
        Math::Space(0.17),
        id("ln"),
        Math::Space(0.17),
        id("Q"),
    ]);
    let a = vec![
        text("A specimen of running text with "),
        Inline::Link {
            text: vec![text("linked words")],
            to: ConceptId(0),
        },
        text(" and a "),
        Inline::Term(vec![text("marked term")]),
        text(". Greek letters α, β and γ share the line with a minus sign − and a degree sign °. "),
        Inline::Emphasis(vec![text("Italic type")]),
        text(" and "),
        Inline::Strong(vec![text("bold type")]),
        text(" sit beside the regular face."),
    ];
    let b = vec![
        text("A second paragraph sets H"),
        Inline::Subscript(vec![text("2")]),
        text("O and x"),
        Inline::Superscript(vec![text("2")]),
        text(" beside an inline equation "),
        Inline::Math(eq(Row(vec![id("a"), op("="), id("b")]))),
        text(". The remaining specimens use a line of their own."),
    ];
    vec![
        Block::Heading {
            level: 1,
            text: vec![text("Page specimen")],
        },
        Block::Paragraph(a),
        Block::Paragraph(b),
        Block::Equation(eq(nernst)),
        Block::Equation(eq(Math::Root {
            index: None,
            body: frac(id("a"), id("b")).into(),
        })),
        Block::Equation(eq(Math::UnderOver {
            base: op("∑").into(),
            under: Some(Row(vec![id("i"), op("="), num("1")]).into()),
            over: Some(id("n").into()),
        })),
        Block::Equation(eq(frac(id("a"), frac(id("b"), id("c"))))),
    ]
}
