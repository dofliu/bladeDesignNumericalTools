//! V&V checks for rotations and frame conventions (REQ-NUM-002).
//!
//! * `rotation_analytic` (L2): properties of proper rotations with exact
//!   answers — orthogonality and det = +1, Rodrigues vs closed-form elementary
//!   rotations, the 120° rotation about (1,1,1)/√3 that permutes the axes,
//!   one-parameter group property, inverse = transpose, exp/log and quaternion
//!   round trips, and the small-angle error bound |θ|²/2 with its order.
//! * `frame_kinematics` (L2): the tilt, cone and pitch sign conventions of
//!   `docs/theory/coordinates.md` §4 through the whole frame chain: the angle
//!   of attack of a rigid rotating blade computed from `R_ib` equals the
//!   closed form atan2(V cos β, Ω r cos β) − θ for every blade and azimuth.
//! * `hub_height` (L4): rotor-apex height of NREL 5 MW from the r-test
//!   ElastoDyn input (TowerHt, Twr2Shft, OverHang, ShftTilt) through the
//!   shaft-tilt convention vs the published hub height (Jonkman et al. 2009).

use crate::{Case, Ctx, Metric, Outcome};
use std::f64::consts::PI;
use wts_io::fast_input::KeyValues;
use wts_math::frames::{self, TurbineAngles};
use wts_math::rotation::{cross, max_abs_diff, norm, small_angle_matrix, Rot3, Vec3};

const D2R: f64 = PI / 180.0;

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

fn int(case: &Case, key: &str) -> Result<usize, String> {
    case.params
        .get(key)
        .and_then(|v| v.as_integer())
        .and_then(|i| usize::try_from(i).ok())
        .ok_or_else(|| format!("missing params.{key}"))
}

/// Deterministic, nearly uniform unit vectors (Fibonacci sphere).
fn fibonacci_axes(n: usize) -> Vec<Vec3> {
    let golden = PI * (3.0 - 5f64.sqrt());
    (0..n)
        .map(|i| {
            let z = 1.0 - 2.0 * (i as f64 + 0.5) / n as f64;
            let r = (1.0 - z * z).sqrt();
            let t = golden * i as f64;
            [r * t.cos(), r * t.sin(), z]
        })
        .collect()
}

fn scale(v: Vec3, s: f64) -> Vec3 {
    [v[0] * s, v[1] * s, v[2] * s]
}

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn rotation_analytic(case: &Case, _ctx: &Ctx) -> Outcome {
    match rotation_analytic_inner(case) {
        Ok(m) => Outcome::Metrics(m),
        Err(e) => Outcome::Error(e),
    }
}

fn rotation_analytic_inner(case: &Case) -> Result<Vec<Metric>, String> {
    let tol_m = tol(case, "matrix_abs")?;
    let tol_rt = tol(case, "roundtrip_rel")?;
    let tol_ord = tol(case, "order_abs")?;
    let axes = fibonacci_axes(int(case, "n_axes")?);
    let n_ang = int(case, "n_angles")?;
    let angles: Vec<f64> = (0..n_ang)
        .map(|j| -PI + 2.0 * PI * j as f64 / (n_ang - 1) as f64)
        .collect();
    let n_rot = axes.len() * angles.len();
    let rot = |a: Vec3, t: f64| Rot3::axis_angle(a, t).map_err(|e| e.to_string());
    let mut out = Vec::new();

    // 1. Proper rotation: RᵀR = I, det = +1.
    let (mut oe, mut de) = (0.0f64, 0.0f64);
    for &a in &axes {
        for &t in &angles {
            let r = rot(a, t)?;
            oe = oe.max(r.orthogonality_error());
            de = de.max((r.det() - 1.0).abs());
        }
    }
    out.push(Metric::new(
        format!("Rodrigues 正交性 max|RᵀR − I|({n_rot} 個旋轉)"),
        format!("{oe:.2e}"),
        "0",
        format!("≤ {tol_m:e}"),
        oe <= tol_m,
    ));
    out.push(Metric::new(
        "行列式 max|det R − 1|",
        format!("{de:.2e}"),
        "0",
        format!("≤ {tol_m:e}"),
        de <= tol_m,
    ));

    // 2. Rodrigues about the coordinate axes = closed-form elementary rotations.
    let mut e = 0.0f64;
    for &t in &angles {
        e = e.max(max_abs_diff(
            &rot([1.0, 0.0, 0.0], t)?.matrix(),
            &Rot3::about_x(t).matrix(),
        ));
        e = e.max(max_abs_diff(
            &rot([0.0, 1.0, 0.0], t)?.matrix(),
            &Rot3::about_y(t).matrix(),
        ));
        e = e.max(max_abs_diff(
            &rot([0.0, 0.0, 1.0], t)?.matrix(),
            &Rot3::about_z(t).matrix(),
        ));
    }
    out.push(Metric::new(
        "Rodrigues 與 x/y/z 基本旋轉封閉式最大差",
        format!("{e:.2e}"),
        "0",
        format!("≤ {tol_m:e}"),
        e <= tol_m,
    ));

    // 3. 120° about (1,1,1)/√3: x̂ → ŷ, ŷ → ẑ, ẑ → x̂ (exact permutation).
    let r = rot([1.0, 1.0, 1.0], 2.0 * PI / 3.0)?;
    let perm = [[0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
    let e = max_abs_diff(&r.matrix(), &perm);
    out.push(Metric::new(
        "繞 (1,1,1)/√3 轉 120° = 軸循環置換 最大差",
        format!("{e:.2e}"),
        "0(x̂→ŷ→ẑ→x̂)",
        format!("≤ {tol_m:e}"),
        e <= tol_m,
    ));

    // 4. Group property R(n,a)R(n,b) = R(n,a+b); 5. inverse Rᵀ = R(n,−φ), R Rᵀ = I.
    let (mut eg, mut ei) = (0.0f64, 0.0f64);
    for &a in &axes {
        for &t in &angles {
            let r1 = rot(a, t)?;
            let r2 = rot(a, 0.37 * t + 0.5)?;
            let r12 = rot(a, 1.37 * t + 0.5)?;
            eg = eg.max(max_abs_diff(&(r1 * r2).matrix(), &r12.matrix()));
            ei = ei.max(max_abs_diff(
                &r1.transpose().matrix(),
                &rot(a, -t)?.matrix(),
            ));
            ei = ei.max(max_abs_diff(
                &(r1 * r1.inverse()).matrix(),
                &Rot3::IDENTITY.matrix(),
            ));
        }
    }
    out.push(Metric::new(
        "組合 R(n̂,a)·R(n̂,b) = R(n̂,a+b) 最大差",
        format!("{eg:.2e}"),
        "0",
        format!("≤ {tol_m:e}"),
        eg <= tol_m,
    ));
    out.push(Metric::new(
        "逆轉換 Rᵀ = R(n̂,−φ)、R·Rᵀ = I 最大差",
        format!("{ei:.2e}"),
        "0",
        format!("≤ {tol_m:e}"),
        ei <= tol_m,
    ));

    // 6. exp/log round trip (angles in (0, 3]) and quaternion round trip.
    let (mut el, mut eq) = (0.0f64, 0.0f64);
    for &a in &axes {
        for &t in &angles {
            let r = rot(a, t)?;
            let q = r.to_quaternion();
            let rq = Rot3::from_quaternion(q).map_err(|e| e.to_string())?;
            eq = eq.max(max_abs_diff(&r.matrix(), &rq.matrix()));
            let th = t.abs();
            if th > 0.0 && th <= 3.0 {
                let phi = scale(a, t);
                let back = Rot3::from_rotation_vector(phi)
                    .map_err(|e| e.to_string())?
                    .to_rotation_vector();
                el = el.max(norm(sub(back, phi)) / th);
            }
        }
    }
    out.push(Metric::new(
        "旋轉向量 exp→log 往返相對誤差(0 < φ ≤ 3)",
        format!("{el:.2e}"),
        "0",
        format!("≤ {tol_rt:e}"),
        el <= tol_rt,
    ));
    out.push(Metric::new(
        "四元數 DCM→q→DCM 往返最大差",
        format!("{eq:.2e}"),
        "0",
        format!("≤ {tol_m:e}"),
        eq <= tol_m,
    ));

    // 7. Small-angle linearisation: error ≤ |θ|²/2 and observed order 2.
    let thetas = floats(case, "small_angles")?;
    let mut worst_ratio = 0.0f64;
    let mut errs = Vec::new();
    for &t in &thetas {
        let mut emax = 0.0f64;
        for &a in &axes {
            let th = scale(a, t);
            let exact = Rot3::from_rotation_vector(th).map_err(|e| e.to_string())?;
            let ex = max_abs_diff(&small_angle_matrix(th), &exact.matrix());
            emax = emax.max(ex);
            worst_ratio = worst_ratio.max(ex / (0.5 * t * t));
        }
        errs.push(emax);
    }
    out.push(Metric::new(
        "小角度近似 I + [θ]× 誤差 / (|θ|²/2) 最大值",
        format!("{worst_ratio:.4}"),
        "≤ 1(式 C-10 上界)",
        "≤ 1",
        worst_ratio <= 1.0,
    ));
    let k = thetas.len();
    if k < 2 {
        return Err("params.small_angles needs ≥ 2 values".into());
    }
    let p = (errs[k - 2] / errs[k - 1]).ln() / (thetas[k - 2] / thetas[k - 1]).ln();
    out.push(Metric::new(
        format!(
            "小角度近似誤差觀測階數(θ = {} → {})",
            thetas[k - 2],
            thetas[k - 1]
        ),
        format!("{p:.4}"),
        "2",
        format!("|Δ| ≤ {tol_ord}"),
        (p - 2.0).abs() <= tol_ord,
    ));
    Ok(out)
}

pub fn frame_kinematics(case: &Case, _ctx: &Ctx) -> Outcome {
    match frame_kinematics_inner(case) {
        Ok(m) => Outcome::Metrics(m),
        Err(e) => Outcome::Error(e),
    }
}

fn frame_kinematics_inner(case: &Case) -> Result<Vec<Metric>, String> {
    let tol_a = tol(case, "angle_abs")?;
    let tol_m = tol(case, "matrix_abs")?;
    let winds = floats(case, "wind_speed")?;
    let omegas = floats(case, "rotor_speed_rpm")?;
    let radii = floats(case, "radius")?;
    let pitches = floats(case, "pitch_deg")?;
    let cones = floats(case, "precone_deg")?;
    let n_b = int(case, "n_blades")?;
    let n_psi = int(case, "n_azimuth")?;
    let mut out = Vec::new();

    // Angle of attack of a rigid rotating blade (no induction), from the frame
    // chain: W = V x̂_i − Ω x̂_s × p, α = atan2(W·x̂_b, W·ŷ_b) (coordinates.md
    // §4, eq. C-16), vs the closed form atan2(V cos β, Ω r cos β) − θ.
    let (mut err, mut n) = (0.0f64, 0usize);
    let mut sign_ok = true;
    for &v in &winds {
        for &rpm in &omegas {
            let om = rpm * PI / 30.0;
            for &r in &radii {
                for &pd in &pitches {
                    for &cd in &cones {
                        for j in 0..n_psi {
                            for k in 1..=n_b {
                                let ang = TurbineAngles {
                                    azimuth: 2.0 * PI * j as f64 / n_psi as f64,
                                    precone: cd * D2R,
                                    pitch: pd * D2R,
                                    ..Default::default()
                                };
                                let rib = frames::blade_dcm(&ang, k, n_b);
                                let p = rib.apply([0.0, 0.0, r]);
                                let vel = cross(scale([1.0, 0.0, 0.0], om), p);
                                let w = rib.apply_inverse(sub([v, 0.0, 0.0], vel));
                                let alpha = w[0].atan2(w[1]);
                                let b = cd * D2R;
                                let exact = (v * b.cos()).atan2(om * r * b.cos()) - pd * D2R;
                                err = err.max((alpha - exact).abs());
                                // Feathering (larger θ) must lower α.
                                if pd > 0.0 && alpha >= (v * b.cos()).atan2(om * r * b.cos()) {
                                    sign_ok = false;
                                }
                                n += 1;
                            }
                        }
                    }
                }
            }
        }
    }
    out.push(Metric::new(
        format!("剛性旋轉葉片攻角 由 R_ib 計算 vs 封閉式 最大差(rad,{n} 組)"),
        format!("{err:.2e}"),
        "atan2(V cos β, Ω r cos β) − θ",
        format!("≤ {tol_a:e}"),
        err <= tol_a,
    ));
    out.push(Metric::new(
        "正槳距(朝順槳)使攻角減小",
        if sign_ok { "是" } else { "否" },
        "是",
        "全部成立",
        sign_ok,
    ));

    // Tilt: x̂_s = (cos τ, 0, sin τ) with τ = ShftTilt (downwind end up for τ > 0).
    let mut e = 0.0f64;
    for &td in &[-5.0f64, 0.0, 6.0] {
        let t = td * D2R;
        let xs = frames::shaft_tilt(t).column(0);
        e = e.max(norm(sub(xs, [t.cos(), 0.0, t.sin()])));
    }
    out.push(Metric::new(
        "主軸仰角 x̂_s = (cos τ, 0, sin τ) 最大差",
        format!("{e:.2e}"),
        "0",
        format!("≤ {tol_m:e}"),
        e <= tol_m,
    ));

    // Cone: blade-1 axis ẑ_c = (sin β, 0, cos β) at ψ = 0 (β > 0 downwind).
    let mut e = 0.0f64;
    for &cd in &cones {
        let b = cd * D2R;
        let zc = frames::cone(1, n_b, b).column(2);
        e = e.max(norm(sub(zc, [b.sin(), 0.0, b.cos()])));
    }
    out.push(Metric::new(
        "錐角 ẑ_c = (sin β, 0, cos β)(葉片 1、ψ = 0)最大差",
        format!("{e:.2e}"),
        "0",
        format!("≤ {tol_m:e}"),
        e <= tol_m,
    ));

    // Azimuth: blade velocity direction at ψ = 0 is −ŷ (rotation about +x̂_s),
    // i.e. the leading edge faces −ŷ_b and ŷ_b points to the trailing edge.
    let rib = frames::blade_dcm(&TurbineAngles::default(), 1, n_b);
    let vel = cross([1.0, 0.0, 0.0], rib.apply([0.0, 0.0, 1.0]));
    let e = norm(sub(vel, rib.apply([0.0, -1.0, 0.0])));
    out.push(Metric::new(
        "ψ = 0 時葉片速度方向 = −ŷ_b(前緣朝 −ŷ_b)差",
        format!("{e:.2e}"),
        "0",
        format!("≤ {tol_m:e}"),
        e <= tol_m,
    ));
    Ok(out)
}

pub fn hub_height(case: &Case, ctx: &Ctx) -> Outcome {
    let Some(file) = case.reference.get("elastodyn").and_then(|v| v.as_str()) else {
        return Outcome::Error("missing reference.elastodyn".into());
    };
    let path = ctx.path(file);
    if !path.exists() {
        return Outcome::NoData(format!(
            "{} not found; run scripts/fetch-refdata.sh",
            path.display()
        ));
    }
    let kv = match std::fs::read_to_string(&path) {
        Ok(t) => KeyValues::parse(&t),
        Err(e) => return Outcome::Error(format!("read {}: {e}", path.display())),
    };
    let (Some(tower), Some(t2s), Some(oh), Some(tilt)) = (
        kv.f64("TowerHt"),
        kv.f64("Twr2Shft"),
        kv.f64("OverHang"),
        kv.f64("ShftTilt"),
    ) else {
        return Outcome::Error("TowerHt/Twr2Shft/OverHang/ShftTilt not found".into());
    };
    let (Some(href), Ok(tol_h)) = (
        case.reference.get("hub_height").and_then(|v| v.as_float()),
        tol(case, "height_abs"),
    ) else {
        return Outcome::Error("missing reference.hub_height or tolerance.height_abs".into());
    };
    let height = |shft_tilt: f64| {
        let a = TurbineAngles {
            shaft_tilt: shft_tilt,
            ..Default::default()
        };
        tower + t2s + frames::apex_offset(&a, oh)[2]
    };
    let h = height(tilt * D2R);
    // Opposite rotation sense, to show the check discriminates the convention.
    let h_wrong = height(-tilt * D2R);
    Outcome::Metrics(vec![
        Metric::new(
            format!("轉子頂點高度 TowerHt + Twr2Shft + OverHang·x̂_s·ẑ(ShftTilt = {tilt}°)(m)"),
            format!("{h:.5}"),
            href,
            format!("|Δ| ≤ {tol_h} m"),
            (h - href).abs() <= tol_h,
        ),
        Metric::new(
            "對照:仰角旋轉方向相反時的高度(m,應不符合)",
            format!("{h_wrong:.5}"),
            href,
            format!("|Δ| > {tol_h} m"),
            (h_wrong - href).abs() > tol_h,
        ),
    ])
}
