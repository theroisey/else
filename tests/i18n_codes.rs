//! Every error code the API can send has an `err.<code>` text in the Turkish dictionary,
//! which the locale parity test then requires in every other locale.

use std::fs;
use std::path::Path;

fn rust_files(dir: &Path, out: &mut Vec<String>) {
    for e in fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            rust_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(fs::read_to_string(&p).unwrap());
        }
    }
}

/// The quoted code after each `prefix` in `src`.
fn quoted_after(src: &str, prefix: &str, out: &mut Vec<String>) {
    for (i, _) in src.match_indices(prefix) {
        let rest = &src[i + prefix.len()..];
        if let Some(end) = rest.find('"') {
            let code = &rest[..end];
            if !code.is_empty() && code.chars().all(|c| c.is_ascii_lowercase() || c == '_') {
                out.push(code.to_owned());
            }
        }
    }
}

#[test]
fn every_api_error_code_has_a_text() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut sources = Vec::new();
    rust_files(&root.join("src"), &mut sources);
    let mut codes = Vec::new();
    for s in &sources {
        for p in ["Invalid(\"", "Conflict(\"", "TooLarge(\""] {
            quoted_after(s, p, &mut codes);
        }
    }
    let error_rs = fs::read_to_string(root.join("src/error.rs")).unwrap();
    quoted_after(&error_rs, "=> \"", &mut codes);
    let triggers = &error_rs[error_rs.find("TRIGGER_CODES").unwrap()..];
    let triggers = &triggers[..triggers.find("];").unwrap()];
    quoted_after(triggers, "    \"", &mut codes);
    codes.sort();
    codes.dedup();
    assert!(codes.len() > 40, "scan found too few codes: {codes:?}");
    let tr = fs::read_to_string(root.join("web/src/i18n/tr.ts")).unwrap();
    let missing: Vec<_> = codes
        .iter()
        .filter(|c| !tr.contains(&format!("\"err.{c}\":")))
        .collect();
    assert!(missing.is_empty(), "codes without err.<code>: {missing:?}");
}
