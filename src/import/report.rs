//! The import report: checks (legacy vs imported), notes and explained exceptions.
//! Written to `import-report.md` and, row by row, to `import_log`.

use rusqlite::{Transaction, params};

use crate::db::DbError;

struct Check {
    section: &'static str,
    item: String,
    legacy: String,
    imported: String,
}

impl Check {
    fn ok(&self) -> bool {
        self.legacy == self.imported
    }
}

#[derive(Default)]
pub struct Report {
    checks: Vec<Check>,
    notes: Vec<(&'static str, String)>,
    explained: Vec<(&'static str, String, String, &'static str)>,
}

/// Minor units as a decimal amount with its code, e.g. `1234.50 EUR`. Exponents follow
/// the `currencies` table (JPY 0, KWD 3, others 2). Integer arithmetic only.
pub fn money(amount: i128, currency: &str) -> String {
    let exp: u32 = match currency {
        "JPY" => 0,
        "KWD" => 3,
        _ => 2,
    };
    if exp == 0 {
        return format!("{amount} {currency}");
    }
    let unit = 10i128.pow(exp);
    let sign = if amount < 0 { "-" } else { "" };
    let a = amount.unsigned_abs();
    let unit = unit as u128;
    format!(
        "{sign}{}.{:0width$} {currency}",
        a / unit,
        a % unit,
        width = exp as usize
    )
}

/// Escapes a value for a markdown table cell.
fn cell(s: &str) -> String {
    s.replace('|', "\\|").replace('\n', " ")
}

/// Sections in first-seen order.
fn sections<'a>(names: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    let mut out: Vec<&str> = Vec::new();
    for n in names {
        if !out.contains(&n) {
            out.push(n);
        }
    }
    out
}

impl Report {
    /// A fact the operator must see: a placeholder, a skipped record, a filled value.
    pub fn note(&mut self, section: &'static str, line: String) {
        self.notes.push((section, line));
    }

    /// A reconciliation value; it passes only when both sides are equal.
    pub fn check(&mut self, section: &'static str, item: String, legacy: String, imported: String) {
        self.checks.push(Check {
            section,
            item,
            legacy,
            imported,
        });
    }

    /// A known, reasoned difference, already folded into the matching check.
    pub fn explained(
        &mut self,
        section: &'static str,
        item: String,
        amount: String,
        reason: &'static str,
    ) {
        self.explained.push((section, item, amount, reason));
    }

    pub fn differences(&self) -> usize {
        self.checks.iter().filter(|c| !c.ok()).count()
    }

    pub fn write_log(&self, tx: &Transaction) -> Result<(), DbError> {
        let mut st = tx.prepare("INSERT INTO import_log(section, item, legacy, imported, ok) VALUES (?1, ?2, ?3, ?4, ?5)")?;
        for c in &self.checks {
            st.execute(params![
                c.section,
                c.item,
                c.legacy,
                c.imported,
                c.ok() as i64
            ])?;
        }
        for (section, line) in &self.notes {
            st.execute(params![section, line, None::<String>, None::<String>, 1])?;
        }
        for (section, item, amount, reason) in &self.explained {
            st.execute(params![section, item, amount, reason, 1])?;
        }
        Ok(())
    }

    pub fn markdown(&self, source: &str) -> String {
        let mut md = String::from("# Import report\n\n");
        md += &format!("Source: `{}`\n\n", cell(source));
        let diff = self.differences();
        md += &if diff == 0 {
            format!(
                "**Result: clean.** {} checks, 0 differences.\n",
                self.checks.len()
            )
        } else {
            format!(
                "**Result: {diff} differences** in {} checks. Do not go live.\n",
                self.checks.len()
            )
        };
        if diff > 0 {
            md += "\n## Differences\n\n| Section | Item | Legacy | Imported |\n|---|---|---|---|\n";
            for c in self.checks.iter().filter(|c| !c.ok()) {
                md += &format!(
                    "| {} | {} | {} | {} |\n",
                    c.section,
                    cell(&c.item),
                    cell(&c.legacy),
                    cell(&c.imported)
                );
            }
        }
        for s in sections(self.explained.iter().map(|e| e.0)) {
            md += &format!("\n## {s}\n\n| Item | Amount | Reason |\n|---|---|---|\n");
            for (_, item, amount, reason) in self.explained.iter().filter(|e| e.0 == s) {
                md += &format!("| {} | {} | {} |\n", cell(item), cell(amount), reason);
            }
        }
        for s in sections(self.notes.iter().map(|n| n.0)) {
            md += &format!("\n## {s}\n\n");
            for (_, line) in self.notes.iter().filter(|n| n.0 == s) {
                md += &format!("- {}\n", line.replace('\n', " "));
            }
        }
        for s in sections(self.checks.iter().map(|c| c.section)) {
            md +=
                &format!("\n## Check: {s}\n\n| Item | Legacy | Imported | |\n|---|---|---|---|\n");
            for c in self.checks.iter().filter(|c| c.section == s) {
                let mark = if c.ok() { "ok" } else { "**DIFF**" };
                md += &format!(
                    "| {} | {} | {} | {mark} |\n",
                    cell(&c.item),
                    cell(&c.legacy),
                    cell(&c.imported)
                );
            }
        }
        md
    }
}
