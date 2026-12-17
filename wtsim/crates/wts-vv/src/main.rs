//! WTSim verification & validation (V&V) harness.
//!
//! Usage: `cargo run -p wts-vv -- [--root <wtsim dir>] [--report <path>]`
//!
//! Reads every `vv/cases/*.toml`, runs the registered check named by its
//! `check` field, prints a summary and writes `vv/REPORT.md`.
//!
//! Exit status is non-zero when any case with `status = "active"` fails or
//! cannot find its reference data. Cases with `status = "open"` (known,
//! documented discrepancies under investigation) are reported but do not fail
//! the run; they must never be used to hide a regression (see docs/AUTOPILOT.md).

mod checks;
mod conventions;
mod numerics;
mod rotations;

use serde::Deserialize;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// One V&V case as stored in `vv/cases/<id>.toml`.
#[derive(Debug, Deserialize)]
pub struct Case {
    pub id: String,
    pub title: String,
    /// Evidence level, see docs/CERTIFICATION_VV.md (L1 … L6).
    pub level: String,
    pub requirements: Vec<String>,
    /// Name of the registered check function (see `checks::run`).
    pub check: String,
    /// `active` | `open` | `retired`.
    pub status: String,
    #[serde(default)]
    pub reference: BTreeMap<String, toml::Value>,
    #[serde(default)]
    pub params: BTreeMap<String, toml::Value>,
    #[serde(default)]
    pub tolerance: BTreeMap<String, toml::Value>,
    #[serde(default)]
    pub notes: String,
}

/// One compared quantity.
#[derive(Debug, Clone)]
pub struct Metric {
    pub name: String,
    pub value: String,
    pub reference: String,
    pub criterion: String,
    pub pass: bool,
}

impl Metric {
    pub fn new(
        name: impl Into<String>,
        value: impl ToString,
        reference: impl ToString,
        criterion: impl Into<String>,
        pass: bool,
    ) -> Self {
        Metric {
            name: name.into(),
            value: value.to_string(),
            reference: reference.to_string(),
            criterion: criterion.into(),
            pass,
        }
    }
}

/// Outcome of a check.
#[derive(Debug)]
pub enum Outcome {
    Metrics(Vec<Metric>),
    /// Reference data not present (run scripts/fetch-refdata.sh).
    NoData(String),
    /// The check itself could not run (bad case file, parse error…).
    Error(String),
}

pub struct Ctx<'a> {
    pub root: &'a Path,
}

impl Ctx<'_> {
    pub fn path(&self, rel: &str) -> PathBuf {
        self.root.join(rel)
    }
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum Verdict {
    Pass,
    Fail,
    NoData,
    Error,
}

impl Verdict {
    fn label(self) -> &'static str {
        match self {
            Verdict::Pass => "PASS",
            Verdict::Fail => "FAIL",
            Verdict::NoData => "NO-DATA",
            Verdict::Error => "ERROR",
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let mut root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut report: Option<PathBuf> = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--root" if i + 1 < args.len() => {
                root = PathBuf::from(&args[i + 1]);
                i += 1;
            }
            "--report" if i + 1 < args.len() => {
                report = Some(PathBuf::from(&args[i + 1]));
                i += 1;
            }
            a => {
                eprintln!("unknown argument {a}");
                return ExitCode::from(2);
            }
        }
        i += 1;
    }
    let root = root.canonicalize().unwrap_or(root);
    let report = report.unwrap_or_else(|| root.join("vv/REPORT.md"));

    let mut files: Vec<PathBuf> = match std::fs::read_dir(root.join("vv/cases")) {
        Ok(rd) => rd
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "toml"))
            .collect(),
        Err(e) => {
            eprintln!("cannot read vv/cases: {e}");
            return ExitCode::from(2);
        }
    };
    files.sort();

    let ctx = Ctx { root: &root };
    let mut rows = Vec::new();
    let mut blocking = 0usize;
    for f in &files {
        let text = match std::fs::read_to_string(f) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("{}: {e}", f.display());
                blocking += 1;
                continue;
            }
        };
        let case: Case = match toml::from_str(&text) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("{}: invalid case file: {e}", f.display());
                blocking += 1;
                continue;
            }
        };
        if case.status == "retired" {
            continue;
        }
        let outcome = checks::run(&case, &ctx);
        let verdict = match &outcome {
            Outcome::Metrics(m) if m.iter().all(|x| x.pass) && !m.is_empty() => Verdict::Pass,
            Outcome::Metrics(_) => Verdict::Fail,
            Outcome::NoData(_) => Verdict::NoData,
            Outcome::Error(_) => Verdict::Error,
        };
        let active = case.status == "active";
        if active && verdict != Verdict::Pass {
            blocking += 1;
        }
        println!(
            "{:<6} {:<14} [{}] {}{}",
            verdict.label(),
            case.id,
            case.status,
            case.title,
            match &outcome {
                Outcome::NoData(m) | Outcome::Error(m) => format!(" — {m}"),
                _ => String::new(),
            }
        );
        rows.push((case, verdict, outcome));
    }

    let md = render_report(&rows);
    if let Err(e) = std::fs::write(&report, md) {
        eprintln!("cannot write {}: {e}", report.display());
        return ExitCode::from(2);
    }
    println!(
        "\n{} case(s), {} blocking problem(s); report: {}",
        rows.len(),
        blocking,
        report.display()
    );
    if blocking == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Escape a value for use inside a Markdown table cell.
fn cell(v: &str) -> String {
    v.replace('|', "\\|").replace('\n', " ")
}

fn render_report(rows: &[(Case, Verdict, Outcome)]) -> String {
    let mut s = String::new();
    let _ = writeln!(s, "# WTSim V&V 報告\n");
    let _ = writeln!(
        s,
        "> 由 `cargo run -p wts-vv` 自動產生,請勿手動編輯。案例定義在 `vv/cases/`,\n\
         > 證據等級定義見 `docs/CERTIFICATION_VV.md`。\n"
    );
    let n_pass = rows.iter().filter(|r| r.1 == Verdict::Pass).count();
    let _ = writeln!(s, "通過 {n_pass} / {} 個案例。\n", rows.len());
    let _ = writeln!(s, "| 案例 | 標題 | 等級 | 需求 | 狀態 | 結果 |");
    let _ = writeln!(s, "|---|---|---|---|---|---|");
    for (c, v, _) in rows {
        let _ = writeln!(
            s,
            "| {} | {} | {} | {} | {} | **{}** |",
            c.id,
            cell(&c.title),
            c.level,
            c.requirements.join(", "),
            c.status,
            v.label()
        );
    }
    for (c, v, o) in rows {
        let _ = writeln!(s, "\n## {} — {}\n", c.id, c.title);
        let _ = writeln!(s, "- 結果:**{}**(狀態 `{}`)", v.label(), c.status);
        if let Some(src) = c.reference.get("source").and_then(|x| x.as_str()) {
            let _ = writeln!(s, "- 參考來源:{src}");
        }
        if !c.notes.trim().is_empty() {
            let _ = writeln!(s, "- 說明:{}", c.notes.trim());
        }
        match o {
            Outcome::Metrics(m) => {
                let _ = writeln!(s, "\n| 量 | 本程式 | 參考 | 判準 | 通過 |");
                let _ = writeln!(s, "|---|---|---|---|---|");
                for x in m {
                    let _ = writeln!(
                        s,
                        "| {} | {} | {} | {} | {} |",
                        cell(&x.name),
                        cell(&x.value),
                        cell(&x.reference),
                        cell(&x.criterion),
                        if x.pass { "是" } else { "**否**" }
                    );
                }
            }
            Outcome::NoData(msg) => {
                let _ = writeln!(s, "- 缺參考資料:{msg}");
            }
            Outcome::Error(msg) => {
                let _ = writeln!(s, "- 執行錯誤:{msg}");
            }
        }
    }
    s
}
