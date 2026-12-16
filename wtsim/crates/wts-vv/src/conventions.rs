//! `outb_conventions`: check the sign and kinematic conventions documented in
//! `docs/theory/coordinates.md` against real OpenFAST output (r-test).
//!
//! WTSim adopts the OpenFAST frame definitions (coordinates.md §2–§3) so that
//! code-to-code comparisons need no sign flips. This check confirms, from the
//! reference output alone, the conventions the rest of WTSim will rely on:
//!
//! * azimuth kinematics (coordinates.md eq. C-4): the unwrapped blade-1 azimuth
//!   ψ grows at the rotor speed, ψ(T) − ψ(0) = ∫ 6·Ω_rpm dt [deg];
//! * high-/low-speed shaft relation (eq. C-5): mean(GenSpeed)/mean(RotSpeed)
//!   equals `GBRatio` of the ElastoDyn input;
//! * sign of mean quantities that follow from the frame orientation (§5):
//!   e.g. tower-top fore-aft displacement and blade flapwise root moment are
//!   positive (downwind, +x) under positive thrust.

use crate::{Case, Ctx, Metric, Outcome};
use wts_io::fast_input::KeyValues;

/// Unwrap an angle signal in degrees (remove ±360° jumps).
pub fn unwrap_deg(x: &[f64]) -> Vec<f64> {
    let mut out = Vec::with_capacity(x.len());
    let mut offset = 0.0;
    for (i, &v) in x.iter().enumerate() {
        if i > 0 {
            let d = v - x[i - 1];
            if d < -180.0 {
                offset += 360.0;
            } else if d > 180.0 {
                offset -= 360.0;
            }
        }
        out.push(v + offset);
    }
    out
}

/// Trapezoidal integral of `y` over `t`.
pub fn trapz(t: &[f64], y: &[f64]) -> f64 {
    t.windows(2)
        .zip(y.windows(2))
        .map(|(tw, yw)| 0.5 * (tw[1] - tw[0]) * (yw[0] + yw[1]))
        .sum()
}

fn mean(x: &[f64]) -> f64 {
    x.iter().sum::<f64>() / x.len() as f64
}

fn tol(case: &Case, key: &str, default: f64) -> f64 {
    case.tolerance
        .get(key)
        .and_then(|v| v.as_float())
        .unwrap_or(default)
}

pub fn outb_conventions(case: &Case, ctx: &Ctx) -> Outcome {
    let Some(file) = case.reference.get("file").and_then(|v| v.as_str()) else {
        return Outcome::Error("missing reference.file".into());
    };
    let outb = ctx.path(file);
    if !outb.exists() {
        return Outcome::NoData(format!(
            "{} not found; run scripts/fetch-refdata.sh",
            outb.display()
        ));
    }
    let ts = match wts_io::read_outb(&outb) {
        Ok(t) => t,
        Err(e) => return Outcome::Error(format!("read {}: {e}", outb.display())),
    };
    let t = ts.time();
    let mut m = Vec::new();
    let get = |name: &str| {
        ts.channel(name)
            .ok_or_else(|| format!("channel {name} missing"))
    };

    // (C-4) azimuth kinematics.
    let (azi, spd) = match (get("Azimuth"), get("RotSpeed")) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(e), _) | (_, Err(e)) => return Outcome::Error(e),
    };
    let psi = unwrap_deg(azi);
    let d_psi = psi[psi.len() - 1] - psi[0];
    let rate: Vec<f64> = spd.iter().map(|w| 6.0 * w).collect(); // rpm -> deg/s
    let integral = trapz(t, &rate);
    let rel = (d_psi - integral).abs() / integral.abs();
    let tol_k = tol(case, "kinematics_rel", 1e-6);
    m.push(Metric::new(
        "方位角總增量 ψ(T)−ψ(0) (deg)",
        format!("{d_psi:.3}"),
        format!("∫6·RotSpeed dt = {integral:.3}"),
        format!("相對差 {rel:.2e} ≤ {tol_k:e}"),
        rel <= tol_k && d_psi > 0.0,
    ));

    // (C-5) gearbox ratio, sign of HSS speed.
    if let Some(ed) = case.reference.get("elastodyn").and_then(|v| v.as_str()) {
        let gb = std::fs::read_to_string(ctx.path(ed))
            .ok()
            .and_then(|s| KeyValues::parse(&s).f64("GBRatio"));
        match (gb, get("GenSpeed")) {
            (Some(gb), Ok(gen)) => {
                let ratio = mean(gen) / mean(spd);
                let rel = (ratio - gb).abs() / gb;
                let tol_g = tol(case, "gearbox_rel", 1e-3);
                m.push(Metric::new(
                    "mean(GenSpeed)/mean(RotSpeed)",
                    format!("{ratio:.4}"),
                    format!("GBRatio = {gb}"),
                    format!("相對差 {rel:.2e} ≤ {tol_g:e}"),
                    rel <= tol_g,
                ));
            }
            (None, _) => return Outcome::Error(format!("GBRatio not found in {ed}")),
            (_, Err(e)) => return Outcome::Error(e),
        }
    }

    // §5 signs of mean values.
    if let Some(signs) = case.params.get("mean_sign").and_then(|v| v.as_table()) {
        for (name, s) in signs {
            let want = s.as_str().unwrap_or("?");
            let ch = match get(name) {
                Ok(c) => c,
                Err(e) => return Outcome::Error(e),
            };
            let mu = mean(ch);
            let ok = match want {
                "+" => mu > 0.0,
                "-" => mu < 0.0,
                _ => return Outcome::Error(format!("mean_sign.{name} must be \"+\" or \"-\"")),
            };
            m.push(Metric::new(
                format!("{name} 平均值符號"),
                format!("{mu:.4}"),
                want,
                format!("平均值為 {want}"),
                ok,
            ));
        }
    }
    Outcome::Metrics(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unwrap_removes_wraps_both_directions() {
        let up = unwrap_deg(&[350.0, 355.0, 0.0, 5.0, 359.0, 3.0]);
        assert_eq!(up, vec![350.0, 355.0, 360.0, 365.0, 359.0, 363.0]);
        let down = unwrap_deg(&[10.0, 2.0, 355.0, 340.0]);
        assert_eq!(down, vec![10.0, 2.0, -5.0, -20.0]);
        assert!(unwrap_deg(&[]).is_empty());
    }

    #[test]
    fn unwrap_then_integral_matches_constant_rotation() {
        // 12 rpm for 10 s = 2 rev = 720 deg, sampled at 0.01 s and wrapped to [0, 360).
        let t: Vec<f64> = (0..=1000).map(|i| i as f64 * 0.01).collect();
        let wrapped: Vec<f64> = t.iter().map(|ti| (72.0 * ti).rem_euclid(360.0)).collect();
        let psi = unwrap_deg(&wrapped);
        assert!((psi[1000] - psi[0] - 720.0).abs() < 1e-9);
        let rate = vec![72.0; t.len()];
        assert!((trapz(&t, &rate) - 720.0).abs() < 1e-9);
    }

    #[test]
    fn trapz_is_exact_for_linear() {
        let t = [0.0, 0.5, 2.0];
        let y = [1.0, 2.0, 5.0]; // y = 1 + 2t
        assert!((trapz(&t, &y) - 6.0).abs() < 1e-12);
    }
}
