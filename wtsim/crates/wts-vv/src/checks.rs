//! Registered V&V checks. Each check reads its inputs from the case file and
//! returns metrics compared against reference values and tolerances.

use crate::{Case, Ctx, Metric, Outcome};
use wts_io::fast_input::KeyValues;

/// Dispatch a case to its check function.
pub fn run(case: &Case, ctx: &Ctx) -> Outcome {
    match case.check.as_str() {
        "outb_consistency" => outb_consistency(case, ctx),
        "outb_conventions" => crate::conventions::outb_conventions(case, ctx),
        "interp_exact" => crate::numerics::interp_exact(case, ctx),
        "interp_convergence" => crate::numerics::interp_convergence(case, ctx),
        "brent_analytic" => crate::numerics::brent_analytic(case, ctx),
        "rotation_analytic" => crate::rotations::rotation_analytic(case, ctx),
        "frame_kinematics" => crate::rotations::frame_kinematics(case, ctx),
        "hub_height" => crate::rotations::hub_height(case, ctx),
        other => Outcome::Error(format!("unknown check {other:?}")),
    }
}

fn str_field<'a>(
    map: &'a std::collections::BTreeMap<String, toml::Value>,
    key: &str,
) -> Result<&'a str, String> {
    map.get(key)
        .and_then(|v| v.as_str())
        .ok_or_else(|| format!("missing string field {key:?}"))
}

/// Read an OpenFAST reference `.outb` and check it against the run settings of
/// its `.fst` input: start time, uniform step = DT (or DT_Out), end time = TMax,
/// number of steps, required channels present, all values finite.
///
/// Purpose: proves the binary reader decodes real OpenFAST output, so later
/// code-to-code comparisons rest on correctly read reference data.
fn outb_consistency(case: &Case, ctx: &Ctx) -> Outcome {
    let (outb, fst) = match (
        str_field(&case.reference, "file"),
        str_field(&case.reference, "input"),
    ) {
        (Ok(a), Ok(b)) => (ctx.path(a), ctx.path(b)),
        (Err(e), _) | (_, Err(e)) => return Outcome::Error(e),
    };
    if !outb.exists() || !fst.exists() {
        return Outcome::NoData(format!(
            "{} not found; run scripts/fetch-refdata.sh",
            outb.display()
        ));
    }
    let ts = match wts_io::read_outb(&outb) {
        Ok(t) => t,
        Err(e) => return Outcome::Error(format!("read {}: {e}", outb.display())),
    };
    let kv = match std::fs::read_to_string(&fst) {
        Ok(t) => KeyValues::parse(&t),
        Err(e) => return Outcome::Error(format!("read {}: {e}", fst.display())),
    };
    let (Some(tmax), Some(dt)) = (kv.f64("TMax"), kv.f64("DT")) else {
        return Outcome::Error("TMax/DT not found in .fst".into());
    };
    let dt_out = kv.f64("DT_Out").unwrap_or(dt);
    let tol_t = case
        .tolerance
        .get("time_abs")
        .and_then(toml::Value::as_float)
        .unwrap_or(1e-9);

    let t = ts.time();
    let mut m = Vec::new();
    let t0 = t.first().copied().unwrap_or(f64::NAN);
    m.push(Metric::new(
        "起始時間 (s)",
        t0,
        0.0,
        format!("|Δ| ≤ {tol_t:e}"),
        t0.abs() <= tol_t,
    ));
    let max_step_err = t
        .windows(2)
        .map(|w| (w[1] - w[0] - dt_out).abs())
        .fold(0.0, f64::max);
    m.push(Metric::new(
        "時間步長與 DT_Out 最大差 (s)",
        format!("{max_step_err:.3e}"),
        format!("DT_Out = {dt_out}"),
        format!("≤ {tol_t:e}"),
        max_step_err <= tol_t,
    ));
    let t_end = t.last().copied().unwrap_or(f64::NAN);
    m.push(Metric::new(
        "結束時間 (s)",
        t_end,
        tmax,
        format!("|Δ| ≤ {tol_t:e}"),
        (t_end - tmax).abs() <= tol_t,
    ));
    let expect_steps = (tmax / dt_out).round() as usize + 1;
    m.push(Metric::new(
        "時間步數",
        ts.n_steps(),
        expect_steps,
        "相等",
        ts.n_steps() == expect_steps,
    ));
    if let Some(n) = case
        .params
        .get("n_channels")
        .and_then(toml::Value::as_integer)
    {
        m.push(Metric::new(
            "通道數(含時間)",
            ts.n_channels(),
            n,
            "相等",
            ts.n_channels() as i64 == n,
        ));
    }
    if let Some(req) = case
        .params
        .get("required_channels")
        .and_then(toml::Value::as_array)
    {
        let missing: Vec<&str> = req
            .iter()
            .filter_map(toml::Value::as_str)
            .filter(|n| ts.index_of(n).is_none())
            .collect();
        m.push(Metric::new(
            "必要通道缺少數",
            missing.len(),
            0,
            if missing.is_empty() {
                "= 0".to_string()
            } else {
                format!("= 0(缺 {})", missing.join(", "))
            },
            missing.is_empty(),
        ));
    }
    let n_bad = ts.data.iter().flatten().filter(|x| !x.is_finite()).count();
    m.push(Metric::new("非有限值個數", n_bad, 0, "= 0", n_bad == 0));
    if let Some(ranges) = case.params.get("ranges").and_then(toml::Value::as_table) {
        for (name, r) in ranges {
            let Some(arr) = r.as_array() else { continue };
            let lim: Vec<f64> = arr
                .iter()
                .filter_map(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64)))
                .collect();
            let Some(ch) = ts.channel(name) else {
                m.push(Metric::new(
                    format!("{name} 範圍"),
                    "通道不存在",
                    format!("{lim:?}"),
                    "存在",
                    false,
                ));
                continue;
            };
            let mean = ch.iter().sum::<f64>() / ch.len() as f64;
            let ok = lim.len() == 2 && mean >= lim[0] && mean <= lim[1];
            m.push(Metric::new(
                format!("{name} 平均值(合理性)"),
                format!("{mean:.4}"),
                format!(
                    "[{}, {}]",
                    lim.first().unwrap_or(&f64::NAN),
                    lim.get(1).unwrap_or(&f64::NAN)
                ),
                "落在區間內",
                ok,
            ));
        }
    }
    Outcome::Metrics(m)
}
