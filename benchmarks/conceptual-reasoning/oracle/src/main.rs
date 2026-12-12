//! `oracle-gen`: writes the pilot corpus JSONL and its manifest.

use std::error::Error;
use std::path::PathBuf;

use cr_oracle::corpus::{DEFAULT_SEED, GenConfig, generate};

fn main() -> Result<(), Box<dyn Error>> {
    let mut seed = DEFAULT_SEED;
    let mut groups = 12usize;
    let mut out_dir = PathBuf::from("pilot");
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--seed" => {
                seed = args.next().ok_or("--seed needs a value")?.parse()?;
            }
            "--groups-per-family" => {
                groups = args.next().ok_or("--groups-per-family needs a value")?.parse()?;
            }
            "--out-dir" => out_dir = args.next().ok_or("--out-dir needs a value")?.into(),
            other => return Err(format!("unknown argument {other}").into()),
        }
    }
    let config = GenConfig {
        seed,
        groups_per_family: groups,
    };
    let (jsonl, manifest) = generate(&config);
    std::fs::create_dir_all(&out_dir)?;
    std::fs::write(out_dir.join("pilot.jsonl"), jsonl)?;
    std::fs::write(
        out_dir.join("manifest.json"),
        format!("{}\n", serde_json::to_string_pretty(&manifest)?),
    )?;
    println!(
        "wrote {} records to {}",
        manifest.counts.records,
        out_dir.display()
    );
    Ok(())
}
