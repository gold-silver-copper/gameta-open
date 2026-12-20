//! Run the `song` example on an inclusive range of seeds in one process.
//! `cargo run -p pattern --example batch -- thall 20 31`

#[allow(dead_code)] // `song` has its own main.
mod song;

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [genre, first, last] = args.as_slice() else {
        return Err("usage: batch GENRE[:STYLE] FIRST LAST".into());
    };
    let seed = |s: &str| s.parse::<u64>().map_err(|_| format!("{s}: not a seed"));
    let (first, last) = (seed(first)?, seed(last)?);
    if first > last {
        return Err(format!("empty range: {first}..={last}"));
    }
    for n in first..=last {
        song::run(&[genre.clone(), n.to_string(), format!("{n}.wav")])?;
    }
    Ok(())
}
