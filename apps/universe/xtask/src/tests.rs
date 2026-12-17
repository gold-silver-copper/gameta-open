//! The rules the converters keep, each on a small hand-written fragment.

use crate::build::{Ctx, is_symbol, link_sentences, tex_letter};
use crate::{cnxml, math, wiki, xml};
use atlas_format::{Block, ConceptId, Equation, Inline, Math};

fn ctx() -> Ctx {
    let mut ctx = Ctx::default();
    ctx.links.insert("Natural logarithm".into(), ConceptId(0));
    ctx
}

fn text(s: &str) -> Inline {
    Inline::Text(s.into())
}

#[test]
fn a_navbox_or_hatnote_link_makes_no_edge() {
    let html = r#"<html><head><title>T</title></head><body><section data-mw-section-id="0">
        <div role="note" class="hatnote">See <a rel="mw:WikiLink" title="Natural logarithm">ln</a>.</div>
        <p>It uses the <a rel="mw:WikiLink" title="Natural logarithm">natural logarithm</a>. More.</p>
        <div class="navbox"><a rel="mw:WikiLink" title="Natural logarithm">ln</a></div>
        </section></body></html>"#;
    let doc = xml::parse(html).unwrap();
    let parts = wiki::parts(&doc, &mut ctx()).unwrap();
    let links: Vec<_> = link_sentences(&parts[0].blocks).into_iter().map(|(to, _, q)| (to, q)).collect();
    let quote = "It uses the natural logarithm.".to_string();
    assert_eq!(links, vec![(ConceptId(0), quote)]);
}

#[test]
fn html_converts_to_blocks() {
    let html = r#"<html><body><section data-mw-section-id="1"><h2 id="Use">Use</h2>
        <p>The <i>cell</i> E<sub>0</sub><sup class="mw-ref reference">[1]</sup> rises.</p>
        <ul><li>one</li><li>two</li></ul>
        <dl><dd><math xmlns="http://www.w3.org/1998/Math/MathML" alttext="x"><mi>x</mi></math></dd></dl>
        </section></body></html>"#;
    let doc = xml::parse(html).unwrap();
    let parts = wiki::parts(&doc, &mut ctx()).unwrap();
    let x = Equation { math: Math::Ident("x".into()), plain: "x".into() };
    assert_eq!((parts[0].locator.as_str(), parts[0].title.as_str()), ("Use", "Use"));
    assert_eq!(
        parts[0].blocks,
        vec![
            Block::Paragraph(vec![
                text("The "),
                Inline::Emphasis(vec![text("cell")]),
                text(" E"),
                Inline::Subscript(vec![text("0")]),
                text(" rises."),
            ]),
            Block::List { ordered: false, items: vec![vec![text("one")], vec![text("two")]] },
            Block::Equation(x),
        ]
    );
}

#[test]
fn cnxml_converts_to_blocks() {
    let cnxml = r#"<document xmlns="http://cnx.rice.edu/cnxml" xmlns:m="http://www.w3.org/1998/Math/MathML">
        <title>Mod</title><content><section id="s1"><title>Head</title>
        <para id="p1">The <term id="t1">Nernst equation</term>, <emphasis effect="italics">n</emphasis>:</para>
        <equation id="e1"><m:math><m:mfrac><m:mi>R</m:mi><m:mn>2</m:mn></m:mfrac></m:math></equation>
        <figure id="f1"><caption>gone</caption></figure></section></content>
        <glossary><definition id="d1"><term>Nernst equation</term><meaning>relating</meaning></definition></glossary></document>"#;
    let doc = xml::parse(cnxml).unwrap();
    let parts = cnxml::parts(&doc, &mut ctx()).unwrap();
    let frac = Math::Fraction { over: Box::new(Math::Ident("R".into())), under: Box::new(Math::Number("2".into())) };
    assert_eq!((parts[0].locator.as_str(), parts[0].title.as_str()), ("s1", "Head"));
    assert_eq!(
        parts[0].blocks,
        vec![
            Block::Paragraph(vec![
                text("The "),
                Inline::Term(vec![text("Nernst equation")]),
                text(", "),
                Inline::Emphasis(vec![text("n")]),
                text(":"),
            ]),
            Block::Equation(Equation { math: frac, plain: "R/2".into() }),
        ]
    );
    assert_eq!(parts[1].locator, "d1");
    let def = Block::Definition { term: vec![text("Nernst equation")], meaning: vec![text("relating")] };
    assert_eq!(parts[1].blocks, vec![def]);
}

fn link(words: &str) -> Inline {
    Inline::Link { text: vec![text(words)], to: ConceptId(0) }
}

fn quotes(blocks: &[Block]) -> Vec<String> {
    link_sentences(blocks).into_iter().map(|(_, _, q)| q).collect()
}

#[test]
fn a_legend_link_quotes_the_equation_and_its_introduction() {
    let blocks = vec![
        Block::Paragraph(vec![text("Ions move. The potential is as follows:")]),
        Block::Equation(Equation { math: Math::Ident("E".into()), plain: "E = RT".into() }),
        Block::Paragraph(vec![text("where")]),
        Block::List {
            ordered: false,
            items: vec![
                vec![text("E = the potential")],
                vec![text("R = the "), link("gas constant"), text(". Fixed.")],
            ],
        },
    ];
    let quote = "The potential is as follows: E = RT where E = the potential R = the gas constant. Fixed.";
    assert_eq!(quotes(&blocks), vec![quote.to_string()]);
}

#[test]
fn a_sentence_that_points_back_quotes_the_one_before() {
    let para = |first: &str| {
        Block::Paragraph(vec![text("Ions balance. "), text(first), text(" is found by the "), link("Nernst equation")])
    };
    assert_eq!(quotes(&[para("It")]), vec!["Ions balance. It is found by the Nernst equation".to_string()]);
    assert_eq!(quotes(&[para("Each")]), vec!["Each is found by the Nernst equation".to_string()]);
}

#[test]
fn a_formula_symbol_is_one_letter_with_an_optional_subscript() {
    assert!(["T", "N_A", "N_{\\mathrm{A}}", "ε"].into_iter().all(is_symbol));
    assert!(!["\\log_a x", "\\ln x", "RT", "E_", ""].into_iter().any(is_symbol));
}

#[test]
fn a_redirect_links_only_by_a_label_or_a_bold_term() {
    let (mut ctx, words) = (Ctx::default(), [text("Boltzmann factor")]);
    ctx.links.insert("Boltzmann factor".into(), ConceptId(0));
    ctx.redirects.insert("Boltzmann factor".into());
    ctx.names.insert(ConceptId(0), ["boltzmann distribution".to_string()].into());
    assert_eq!(ctx.link("Boltzmann factor", &words), None);
    ctx.names.entry(ConceptId(0)).or_default().insert("boltzmann factor".into());
    assert_eq!(ctx.link("Boltzmann factor", &words), Some(ConceptId(0)));
}

#[test]
fn an_unknown_mathml_element_is_an_error() {
    let m = r#"<math xmlns="http://www.w3.org/1998/Math/MathML"><mi>x</mi><mglyph><mi>y</mi></mglyph></math>"#;
    let err = math::equation(&xml::parse(m).unwrap()).unwrap_err();
    assert!(err.contains("mglyph"), "{err}");
}

#[test]
fn a_term_that_is_only_an_alias_stays_local() {
    use crate::build::{Crosswalk, identify};
    let item = serde_json::json!({"labels": {"en": {"value": "Alpha"}}, "aliases": {"en": [{"value": "Beta"}]}});
    let items = [(1, item)].into_iter().collect();
    let none = Crosswalk::default();
    assert_eq!(identify(&items, &none, "Alpha", "s"), Some((1, atlas_format::Identity::Label)));
    assert_eq!(identify(&items, &none, "Beta", "s"), None);
}

/// Item 11 of the review: a defining formula pins a letter only when it is the same equation,
/// operators, operands and subscripts kept (a set of bare letters is not enough).
#[test]
fn a_defining_formula_pins_a_letter_only_of_the_same_equation() {
    use crate::build::defines;
    let id = |s: &str| Math::Ident(s.into());
    let op = |s: &str| Math::Operator(s.into());
    let frac =
        |a: Vec<Math>, b: Vec<Math>| Math::Fraction { over: Box::new(Math::Row(a)), under: Box::new(Math::Row(b)) };
    let fma = Math::Row(vec![id("F"), op("="), id("m"), id("a")]);
    assert_eq!(defines("F = m a", &fma), Some("F".into()));
    assert_eq!(defines("F = m/a", &fma), None);
    assert_eq!(defines("F = m + a^2", &fma), None);
    // A ratio turned over is another law.
    let ratio = Math::Row(vec![id("E"), op("="), frac(vec![id("R"), id("T")], vec![id("z"), id("F")])]);
    assert_eq!(defines("E = \\frac{RT}{zF}", &ratio), Some("E".into()));
    assert_eq!(defines("E = \\frac{zF}{RT}", &ratio), None);
    // A subscript is part of the letter: E_cell is not E.
    assert_eq!(defines("E_{\\mathrm{cell}} = \\frac{RT}{zF}", &ratio), None);
    // \phi is ϕ (and \varphi φ) on both readings of TeX: the law card's and the shape's.
    let phi = Math::Row(vec![id("ϕ"), op("="), id("B"), id("A")]);
    assert_eq!(defines("\\phi = B A", &phi), Some("ϕ".into()));
    assert_eq!(tex_letter("\\phi"), Some("ϕ".into()));
}

/// Round 2, F: a grouped power's base is part of the equation's shape: `{ab}^2` is not
/// `ab^2`, either way round; a grouped base the same on both sides is.
#[test]
fn a_grouped_base_is_kept_in_a_defining_formula() {
    use crate::build::defines;
    let id = |s: &str| Math::Ident(s.into());
    let op = |s: &str| Math::Operator(s.into());
    let num = |s: &str| Math::Number(s.into());
    let sup = |base: Math, sup: Math| Math::Sup { base: Box::new(base), sup: Box::new(sup) };
    let ab2 = Math::Row(vec![id("F"), op("="), id("a"), sup(id("b"), num("2"))]);
    let grouped = Math::Row(vec![id("F"), op("="), sup(Math::Row(vec![id("a"), id("b")]), num("2"))]);
    assert_eq!(defines("F = ab^2", &ab2), Some("F".into()));
    assert_eq!(defines("F = {ab}^2", &ab2), None);
    assert_eq!(defines("F = ab^2", &grouped), None);
    assert_eq!(defines("F = {ab}^2", &grouped), Some("F".into()));
    // Brackets group as written: (a+b)^2 read from TeX and from a tree alike.
    let paren =
        Math::Row(vec![id("F"), op("="), sup(Math::Row(vec![op("("), id("a"), op("+"), id("b"), op(")")]), num("2"))]);
    assert_eq!(defines("F = (a+b)^2", &paren), Some("F".into()));
    // A grouped base under a subscript is not read.
    assert_eq!(defines("F = {ab}_c", &ab2), None);
}

/// Item 11 of the review: the legend after an equation is read sentence by sentence, in
/// order, each once (a sentence ending in a letter of more than one byte included).
#[test]
fn a_legend_is_read_sentence_by_sentence_in_order() {
    use crate::build::legend_symbols;
    use atlas_format::{Concept, ConceptKey, ConceptKind, Field, Identity, Passage, PassageId, SourceId};
    let _ = PassageId(0);
    let concept = |q: u64, label: &str, kind: ConceptKind| Concept {
        key: ConceptKey::Wikidata(q),
        label: label.into(),
        aliases: Vec::new(),
        kind,
        field: Field::Physics,
        field_evidence: Vec::new(),
        identity: Identity::Label,
        ids: Vec::new(),
    };
    let concepts =
        vec![concept(1, "frequency", ConceptKind::Quantity), concept(2, "speed of light", ConceptKind::Constant)];
    let equation = Equation { math: Math::Ident("v".into()), plain: "v = fλ".into() };
    let passage = Passage {
        key: "s#p".into(),
        source: SourceId(0),
        locator: "p".into(),
        title: String::new(),
        about: Vec::new(),
        blocks: vec![
            Block::Paragraph(vec![text("The wave:")]),
            Block::Equation(equation.clone()),
            Block::Paragraph(vec![text("Here, f is the frequency of the wave λ. Then, v is the speed of light.")]),
        ],
    };
    let found: Vec<(String, u32)> =
        legend_symbols(&passage, &equation, &concepts).into_iter().map(|(s, c, _)| (s, c.0)).collect();
    assert_eq!(found, vec![("f".to_string(), 0), ("v".to_string(), 1)]);
}

/// Wikidata's TeX letters read as the law card names them; what is no plain letter is not.
#[test]
fn a_tex_letter_is_the_law_cards_letter() {
    let read = |t: &str| tex_letter(t).filter(|s| is_symbol(s));
    assert_eq!(read(r"\boldsymbol{F}").as_deref(), Some("F"));
    assert_eq!(read(r"\lambda").as_deref(), Some("λ"));
    assert_eq!(read(r"v_{0}").as_deref(), Some("v_0"));
    assert_eq!(read(r"\mathbf{J}_{\text{f}}").as_deref(), Some("J_f"));
    assert_eq!(read(r"\varepsilon_0").as_deref(), Some("ε_0"));
    assert_eq!(read(r"\Delta l"), None);
    assert_eq!(read(r"\hat{n}"), None);
    assert_eq!(read(r"\frac{a}{b}"), None);
}

/// A document is one root: a second root, or text outside it, is an error, not dropped.
#[test]
fn a_document_is_one_root() {
    assert!(xml::parse("<?xml version=\"1.0\"?>\n<a>x</a>\n").is_ok());
    assert!(xml::parse("<a/><b/>").is_err());
    assert!(xml::parse("<a/>text").is_err());
}

/// A crosswalk that is there but cannot be read is an error; only one that is not there is
/// empty.
#[test]
fn a_crosswalk_that_cannot_be_read_is_an_error() {
    use crate::build::Crosswalk;
    let dir = std::env::temp_dir().join(format!("xtask-crosswalk-{}", std::process::id()));
    let made = std::fs::create_dir_all(dir.join("crosswalk.toml"));
    let (unreadable, missing) = (Crosswalk::read(&dir), Crosswalk::read(&dir.join("none")));
    let _ = std::fs::remove_dir_all(&dir);
    assert!(made.is_ok());
    assert!(unreadable.is_err());
    assert!(missing.is_ok_and(|c| c.lines.is_empty()));
}

/// A letter stands for the concept first found for it: evidence that it is another concept is
/// not added to the first's.
#[test]
fn a_letters_evidence_is_only_for_its_own_concept() {
    use crate::build::{Found, claim};
    let ev =
        |q: &str| atlas_format::Evidence { source: atlas_format::SourceId(0), locator: String::new(), quote: q.into() };
    let mut found = Found::new();
    claim(&mut found, "E".into(), ConceptId(1), ev("E is the field"));
    claim(&mut found, "E".into(), ConceptId(2), ev("E is the energy"));
    claim(&mut found, "E".into(), ConceptId(1), ev("E, the field, again"));
    assert_eq!(found.get("E").map(|(c, e)| (c.0, e.len())), Some((1, 2)));
}
