//! `cargo xtask census`: the loose ends of mathematics and physics (`universe::census`),
//! printed as totals and one line per lens and kind, and written to `reports/census.md` and
//! `reports/census.tsv`; with `--hold`, its entries also become the held list its test keeps
//! (`crates/universe/src/census/held.tsv`), which only the integrator writes.

use crate::Result;
use atlas_format::Pack;
use std::path::Path;

pub fn run(root: &Path, hold: bool) -> Result<()> {
    let bytes = std::fs::read(root.join(crate::PACK)).map_err(|e| format!("{}: {e}", crate::PACK))?;
    let pack = Pack::from_bytes(&bytes).map_err(|e| e.to_string())?;
    let census = universe::census::take(&pack)?;
    let tsv = census.tsv();
    print!("{tsv}");
    for (kind, n) in census.totals() {
        println!("total\t{}\t{n}", kind.key());
    }
    println!("total\tall\t{}", census.entries.len());
    let dir = root.join("reports");
    std::fs::create_dir_all(&dir).map_err(|e| format!("reports: {e}"))?;
    std::fs::write(dir.join("census.md"), census.markdown()).map_err(|e| format!("census.md: {e}"))?;
    std::fs::write(dir.join("census.tsv"), tsv).map_err(|e| format!("census.tsv: {e}"))?;
    if hold {
        let held = root.join("crates/universe/src/census/held.tsv");
        std::fs::write(held, census.held()).map_err(|e| format!("held.tsv: {e}"))?;
    }
    Ok(())
}
