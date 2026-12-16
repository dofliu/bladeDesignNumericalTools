//! V&V checks for `wts-math` (REQ-NUM-001, REQ-NUM-004).
//!
//! * `interp_exact` (L2): exact-reproduction properties with analytic answers —
//!   linear and PCHIP reproduce affine data (nodes, interior and linear
//!   extrapolation), bilinear reproduces f = a + bx + cy + dxy, PCHIP keeps
//!   monotone data monotone without overshoot, `Clamp` / `Error` modes.
//! * `interp_convergence` (L3): observed order of the max-norm interpolation
//!   error for a smooth strictly monotone function on uniform grids,
//!   compared with the theoretical order (numerics.md §1.4: linear 2, PCHIP 3).
//! * `brent_analytic` (L2): roots of equations with closed-form solutions.
//!
//! Reference values are computed from closed-form expressions written out in
//! the case files and in `docs/theory/numerics.md`; no tabulated constants.

use crate::{Case, Ctx, Metric, Outcome};
use wts_math::{brent, Bilinear, BrentOptions, Extrapolate, Interp1, InterpError, Method};

fn tol(case: &Case, key: &str) -> Result<f64, String> {
    case.tolerance
        .get(key)
        .and_then(|v| v.as_float())
        .ok_or_else(|| format!("missing tolerance.{key}"))
}

fn floats(case: &Case, key: &str) -> Result<Vec<f64>, String> {
    case.params
        .get(key)
        .and_then(|v| v.as_array())
        .ok_or_else(|| format!("missing params.{key}"))?
        .iter()
        .map(|v| {
            v.as_float()
                .or_else(|| v.as_integer().map(|i| i as f64))
                .ok_or_else(|| format!("params.{key}: not a number"))
        })
        .collect()
}

fn method_name(m: Method) -> &'static str {
    match m {
        Method::Linear => "線性",
        Method::Pchip => "PCHIP",
    }
}

pub fn interp_exact(case: &Case, _ctx: &Ctx) -> Outcome {
    match interp_exact_inner(case) {
        Ok(m) => Outcome::Metrics(m),
        Err(e) => Outcome::Error(e),
    }
}

fn interp_exact_inner(case: &Case) -> Result<Vec<Metric>, String> {
    let mut out = Vec::new();
    let tol_aff = tol(case, "affine_rel")?;
    let nodes = floats(case, "nodes")?;
    let [a0, a1]: [f64; 2] = floats(case, "affine")?
        .try_into()
        .map_err(|_| "params.affine must be [c0, c1]".to_string())?;
    let affine = |x: f64| a0 + a1 * x;
    let (lo, hi) = (nodes[0], nodes[nodes.len() - 1]);
    let span = hi - lo;
    // 2001 query points covering the table and 20 % beyond each end.
    let queries: Vec<f64> = (0..=2000)
        .map(|i| lo - 0.2 * span + 1.4 * span * i as f64 / 2000.0)
        .collect();
    let scale = queries.iter().map(|&x| affine(x).abs()).fold(0.0, f64::max);
    for m in [Method::Linear, Method::Pchip] {
        let y: Vec<f64> = nodes.iter().map(|&x| affine(x)).collect();
        let f =
            Interp1::new(nodes.clone(), y, m, Extrapolate::Linear).map_err(|e| e.to_string())?;
        let mut err = 0.0f64;
        for &q in &queries {
            let v = f.eval(q).map_err(|e| e.to_string())?;
            err = err.max((v - affine(q)).abs());
        }
        let rel = err / scale;
        out.push(Metric::new(
            format!(
                "{} 重現一次函數 {a0} + {a1}·x(含線性外插)最大相對誤差",
                method_name(m)
            ),
            format!("{rel:.2e}"),
            "0(解析解)",
            format!("≤ {tol_aff:e}"),
            rel <= tol_aff,
        ));
    }

    // Bilinear: z = b0 + b1 x + b2 y + b3 x y is reproduced exactly.
    let gx = floats(case, "grid_x")?;
    let gy = floats(case, "grid_y")?;
    let [b0, b1, b2, b3]: [f64; 4] = floats(case, "bilinear")?
        .try_into()
        .map_err(|_| "params.bilinear must have 4 coefficients".to_string())?;
    let fz = |x: f64, y: f64| b0 + b1 * x + b2 * y + b3 * x * y;
    let z: Vec<f64> = gx
        .iter()
        .flat_map(|&x| gy.iter().map(move |&y| fz(x, y)))
        .collect();
    let bl =
        Bilinear::new(gx.clone(), gy.clone(), z, Extrapolate::Linear).map_err(|e| e.to_string())?;
    let (xl, xh) = (gx[0], gx[gx.len() - 1]);
    let (yl, yh) = (gy[0], gy[gy.len() - 1]);
    let (mut err, mut scale) = (0.0f64, 0.0f64);
    for i in 0..=60 {
        for j in 0..=60 {
            let x = xl - 0.1 * (xh - xl) + 1.2 * (xh - xl) * i as f64 / 60.0;
            let y = yl - 0.1 * (yh - yl) + 1.2 * (yh - yl) * j as f64 / 60.0;
            let v = bl.eval(x, y).map_err(|e| e.to_string())?;
            err = err.max((v - fz(x, y)).abs());
            scale = scale.max(fz(x, y).abs());
        }
    }
    let rel = err / scale;
    out.push(Metric::new(
        "雙線性重現 b0+b1x+b2y+b3xy 最大相對誤差",
        format!("{rel:.2e}"),
        "0(解析解)",
        format!("≤ {tol_aff:e}"),
        rel <= tol_aff,
    ));

    // PCHIP shape preservation on monotone step-like data.
    let sx = floats(case, "step_x")?;
    let sy = floats(case, "step_y")?;
    let p = Interp1::new(sx.clone(), sy.clone(), Method::Pchip, Extrapolate::Error)
        .map_err(|e| e.to_string())?;
    let (ymin, ymax) = sy
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &v| {
            (a.min(v), b.max(v))
        });
    let n = 10_000;
    let mut prev = f64::NEG_INFINITY;
    let (mut violations, mut overshoot) = (0usize, 0.0f64);
    for i in 0..=n {
        let q = sx[0] + (sx[sx.len() - 1] - sx[0]) * i as f64 / n as f64;
        let v = p.eval(q).map_err(|e| e.to_string())?;
        if v < prev {
            violations += 1;
        }
        overshoot = overshoot.max(v - ymax).max(ymin - v);
        prev = v;
    }
    out.push(Metric::new(
        "PCHIP 單調資料:相鄰取樣遞減次數(10001 點)",
        violations,
        "0(Fritsch–Carlson 單調保持)",
        "= 0",
        violations == 0,
    ));
    out.push(Metric::new(
        "PCHIP 單調資料:超出資料範圍量",
        format!("{:.2e}", overshoot.max(0.0)),
        "0",
        "≤ 0",
        overshoot <= 0.0,
    ));

    // Extrapolation modes (eq. N-5).
    let c = Interp1::new(sx.clone(), sy.clone(), Method::Pchip, Extrapolate::Clamp)
        .map_err(|e| e.to_string())?;
    let below = c.eval(sx[0] - 1.0).map_err(|e| e.to_string())?;
    let above = c.eval(sx[sx.len() - 1] + 1.0).map_err(|e| e.to_string())?;
    let ok_clamp = below == sy[0] && above == sy[sy.len() - 1];
    out.push(Metric::new(
        "外插 Clamp:表外取端點值",
        format!("{below}, {above}"),
        format!("{}, {}", sy[0], sy[sy.len() - 1]),
        "完全相等",
        ok_clamp,
    ));
    let e = p.eval(sx[sx.len() - 1] + 1e-9);
    let ok_err = matches!(e, Err(InterpError::OutOfRange { .. }));
    out.push(Metric::new(
        "外插 Error:表外回傳錯誤",
        if ok_err {
            "OutOfRange"
        } else {
            "未回傳錯誤"
        },
        "OutOfRange",
        "回傳錯誤",
        ok_err,
    ));
    Ok(out)
}

/// Smooth, strictly monotone test functions for the convergence study.
fn test_function(name: &str) -> Option<fn(f64) -> f64> {
    match name {
        "exp" => Some(f64::exp),
        "sin" => Some(f64::sin),
        "atan" => Some(f64::atan),
        _ => None,
    }
}

/// Max-norm error of the interpolant of `f` on a uniform grid with `n`
/// intervals over [a, b], sampled at `per` points per interval.
pub fn max_error(f: fn(f64) -> f64, a: f64, b: f64, n: usize, m: Method, per: usize) -> f64 {
    let x: Vec<f64> = (0..=n).map(|i| a + (b - a) * i as f64 / n as f64).collect();
    let y: Vec<f64> = x.iter().map(|&v| f(v)).collect();
    let it = Interp1::new(x, y, m, Extrapolate::Error).expect("valid grid");
    let total = n * per;
    (0..=total)
        .map(|i| {
            let q = a + (b - a) * i as f64 / total as f64;
            (it.eval(q).expect("inside") - f(q)).abs()
        })
        .fold(0.0, f64::max)
}

pub fn interp_convergence(case: &Case, _ctx: &Ctx) -> Outcome {
    match interp_convergence_inner(case) {
        Ok(m) => Outcome::Metrics(m),
        Err(e) => Outcome::Error(e),
    }
}

fn interp_convergence_inner(case: &Case) -> Result<Vec<Metric>, String> {
    let fname = case
        .params
        .get("function")
        .and_then(|v| v.as_str())
        .ok_or("missing params.function")?;
    let f = test_function(fname).ok_or_else(|| format!("unknown function {fname:?}"))?;
    let [a, b]: [f64; 2] = floats(case, "interval")?
        .try_into()
        .map_err(|_| "params.interval must be [a, b]".to_string())?;
    let grids: Vec<usize> = floats(case, "intervals")?
        .iter()
        .map(|&v| v as usize)
        .collect();
    if grids.len() < 2 || grids.windows(2).any(|w| w[1] != 2 * w[0]) {
        return Err("params.intervals must double at each level".into());
    }
    let dtol = tol(case, "order_abs")?;
    let mut out = Vec::new();
    for (m, theory) in [(Method::Linear, 2.0), (Method::Pchip, 3.0)] {
        let errs: Vec<f64> = grids
            .iter()
            .map(|&n| max_error(f, a, b, n, m, 64))
            .collect();
        let orders: Vec<f64> = errs.windows(2).map(|w| (w[0] / w[1]).log2()).collect();
        let p = orders[orders.len() - 1];
        let seq = orders
            .iter()
            .map(|o| format!("{o:.3}"))
            .collect::<Vec<_>>()
            .join(", ");
        let errs_s = errs
            .iter()
            .map(|e| format!("{e:.2e}"))
            .collect::<Vec<_>>()
            .join(", ");
        out.push(Metric::new(
            format!(
                "{} 觀測收斂階數(N = {:?};誤差 {errs_s};逐層階數 {seq})",
                method_name(m),
                grids
            ),
            format!("{p:.3}"),
            format!("{theory}(理論)"),
            format!("|p − {theory}| ≤ {dtol}"),
            (p - theory).abs() <= dtol,
        ));
    }
    Ok(out)
}

/// A closed-form test equation: (label, f, bracket, exact root).
type Equation = (&'static str, fn(f64) -> f64, [f64; 2], f64);

fn equations() -> Vec<Equation> {
    // Cardano for the depressed cubic t³ + p t + q = 0 with one real root.
    let (p, q) = (-2.0f64, -5.0f64);
    let disc = (q * q / 4.0 + p * p * p / 27.0).sqrt();
    let cardano = (-q / 2.0 + disc).cbrt() + (-q / 2.0 - disc).cbrt();
    vec![
        ("x² − 2 = 0", |x| x * x - 2.0, [0.0, 2.0], 2f64.sqrt()),
        ("eˣ − 2 = 0", |x| x.exp() - 2.0, [0.0, 1.0], 2f64.ln()),
        (
            "cos x = 0",
            f64::cos,
            [1.0, 2.0],
            std::f64::consts::FRAC_PI_2,
        ),
        (
            "x³ − 2x − 5 = 0(Cardano)",
            |x| x * x * x - 2.0 * x - 5.0,
            [2.0, 3.0],
            cardano,
        ),
        (
            "tan x − 1 = 0",
            |x| x.tan() - 1.0,
            [0.0, 1.5],
            std::f64::consts::FRAC_PI_4,
        ),
    ]
}

pub fn brent_analytic(case: &Case, _ctx: &Ctx) -> Outcome {
    let (rtol, xtol) = match (tol(case, "root_rel"), tol(case, "xtol")) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(e), _) | (_, Err(e)) => return Outcome::Error(e),
    };
    let opts = BrentOptions {
        xtol,
        ..Default::default()
    };
    let mut out = Vec::new();
    for (label, f, [a, b], exact) in equations() {
        let r = match brent(f, a, b, opts) {
            Ok(r) => r,
            Err(e) => return Outcome::Error(format!("{label}: {e}")),
        };
        let rel = (r.x - exact).abs() / exact.abs();
        // Bisection would need ceil(log2((b − a) / xtol)) steps for the same width.
        let bisect = ((b - a) / xtol).log2().ceil() as usize;
        out.push(Metric::new(
            format!(
                "{label} 於 [{a}, {b}](迭代 {}/二分法約 {bisect})",
                r.iterations
            ),
            format!("{:.17}", r.x),
            format!("{exact:.17}"),
            format!("相對誤差 {rel:.2e} ≤ {rtol:e},且迭代數 < 二分法"),
            rel <= rtol && r.iterations < bisect,
        ));
    }
    Outcome::Metrics(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closed_form_cardano_root_is_a_root() {
        let (_, f, _, x) = equations()[3];
        assert!(f(x).abs() < 1e-13);
    }

    #[test]
    fn max_error_is_zero_for_linear_on_affine() {
        fn aff(x: f64) -> f64 {
            1.0 + 2.0 * x
        }
        assert!(max_error(aff, 0.0, 1.0, 4, Method::Linear, 8) < 1e-15);
    }
}
