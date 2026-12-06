//! The connector packs' tool.
//!
//! ```sh
//! cargo run -p cargoframe-packtool -- check connectors          # every pack valid and translated
//! cargo run -p cargoframe-packtool -- build connectors dist     # dist/: packs, catalog.json, catalog.sig
//! cargo run -p cargoframe-packtool -- pubkey                    # the public half of the signing key
//! ```
//!
//! The signing key is read from `CONNECTORS_SIGNING_KEY`: an Ed25519 private key in PEM, as
//! `openssl genpkey -algorithm ed25519` writes it. Only the "Connectors catalog" workflow has it.
//! `build --unsigned` makes a catalog without a signature, for trying the tool; CargoFrame does not
//! use one.

use cargoframe_connectors::pack::catalog::{self, Catalog, Entry};
use cargoframe_connectors::pack::folder::read_folder;
use cargoframe_connectors::pack::manifest::Manifest;
use cargoframe_connectors::pack::validate::{check, complete_translations, untranslated};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn packs(root: &Path) -> Result<Vec<Manifest>, Vec<String>> {
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(root)
        .map_err(|e| vec![format!("{}: {e}", root.display())])?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.join("connector.toml").is_file())
        .collect();
    dirs.sort();
    let mut out = Vec::new();
    let mut problems = Vec::new();
    for dir in dirs {
        let mut m = match read_folder(&dir) {
            Ok(m) => m,
            Err(e) => {
                problems.push(e);
                continue;
            }
        };
        complete_translations(&mut m);
        if dir.file_name().and_then(|n| n.to_str()) != Some(m.id.as_str()) {
            problems.push(format!("{}: the folder must be named like the id", m.id));
        }
        problems.extend(check(&m).into_iter().map(|p| format!("{}: {p}", m.id)));
        problems.extend(
            untranslated(&m)
                .into_iter()
                .map(|p| format!("{}: not translated: {p}", m.id)),
        );
        out.push(m);
    }
    if problems.is_empty() {
        Ok(out)
    } else {
        Err(problems)
    }
}

fn key() -> Result<Vec<u8>, String> {
    let pem = std::env::var("CONNECTORS_SIGNING_KEY")
        .map_err(|_| "CONNECTORS_SIGNING_KEY is not set".to_string())?;
    catalog::pem_der(&pem).ok_or_else(|| "CONNECTORS_SIGNING_KEY is not a PEM key".into())
}

fn run(args: &[String]) -> Result<(), Vec<String>> {
    match args.first().map(String::as_str) {
        Some("check") => {
            let root = PathBuf::from(args.get(1).map(String::as_str).unwrap_or("connectors"));
            let packs = packs(&root)?;
            println!("{} connector packs are valid and translated", packs.len());
            Ok(())
        }
        Some("build") => {
            let root = PathBuf::from(args.get(1).map(String::as_str).unwrap_or("connectors"));
            let out = PathBuf::from(args.get(2).map(String::as_str).unwrap_or("dist"));
            let unsigned = args.iter().any(|a| a == "--unsigned");
            let mut packs = packs(&root)?;
            packs.sort_by_key(|m| m.name.to_lowercase());
            std::fs::create_dir_all(&out).map_err(|e| vec![e.to_string()])?;
            let mut entries = Vec::new();
            for m in &packs {
                let bytes = serde_json::to_vec(m).map_err(|e| vec![e.to_string()])?;
                let entry = Entry::of(m, &bytes);
                std::fs::write(out.join(&entry.file), &bytes).map_err(|e| vec![e.to_string()])?;
                entries.push(entry);
            }
            let c = Catalog {
                schema: cargoframe_connectors::pack::manifest::SCHEMA,
                packs: entries,
            };
            let bytes = serde_json::to_vec_pretty(&c).map_err(|e| vec![e.to_string()])?;
            std::fs::write(out.join(catalog::CATALOG_FILE), &bytes)
                .map_err(|e| vec![e.to_string()])?;
            if unsigned {
                let _ = std::fs::remove_file(out.join(catalog::SIGNATURE_FILE));
                println!("{} packs, catalog NOT signed", packs.len());
                return Ok(());
            }
            let (sig, public) =
                catalog::sign(&bytes, &key().map_err(|e| vec![e])?).map_err(|e| vec![e])?;
            let known = catalog::trusted(&[]).iter().any(|k| k.id == sig.key);
            std::fs::write(
                out.join(catalog::SIGNATURE_FILE),
                serde_json::to_vec(&sig).map_err(|e| vec![e.to_string()])?,
            )
            .map_err(|e| vec![e.to_string()])?;
            println!("{} packs, catalog signed with key {}", packs.len(), sig.key);
            if !known {
                return Err(vec![format!(
                    "CargoFrame does not trust this key yet: add (\"{}\", \"{}\") to KEYS in core/connectors/src/pack/catalog.rs",
                    sig.key,
                    b64(&public)
                )]);
            }
            Ok(())
        }
        Some("pubkey") => {
            let (sig, public) =
                catalog::sign(b"", &key().map_err(|e| vec![e])?).map_err(|e| vec![e])?;
            println!("(\"{}\", \"{}\")", sig.key, b64(&public));
            Ok(())
        }
        _ => Err(vec![
            "use: packtool check [dir] | build [dir] [out] [--unsigned] | pubkey".into(),
        ]),
    }
}

fn b64(bytes: &[u8]) -> String {
    // the standard alphabet, as the catalog's keys are written
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | (u32::from(*b) << (16 - 8 * i)));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(A[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(problems) => {
            for p in problems {
                eprintln!("{p}");
            }
            ExitCode::FAILURE
        }
    }
}
