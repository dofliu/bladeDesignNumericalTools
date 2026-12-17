//! Elementary frame-to-frame rotations of the undeformed turbine, following the
//! OpenFAST (ElastoDyn) frame definitions adopted by WTSim
//! (`docs/theory/coordinates.md` §2–§4, eq. C-3 and C-11 … C-15; REQ-NUM-002).
//!
//! Every function returns the direction cosine matrix `R_jk` of the child frame
//! *k* relative to its parent *j* (columns = child unit vectors in the parent).
//! Angles are radians; their signs follow the OpenFAST input conventions
//! (`NacYaw`, `ShftTilt`, `Azimuth`, `PreCone`, `BlPitch`), so input-file values
//! can be used directly after conversion from degrees. The axis directions of
//! tilt and pitch are derived in coordinates.md §4 and verified by
//! VV-CS-002 (kinematics, L2) and VV-CS-003 (NREL 5 MW hub height, L4).

use crate::rotation::{Rot3, Vec3};
use std::f64::consts::TAU;

/// `R_pd`: nacelle yaw γ about `+ẑ_p` (eq. C-11).
pub fn yaw(gamma: f64) -> Rot3 {
    Rot3::about_z(gamma)
}

/// `R_ds`: shaft tilt. `shft_tilt` is the OpenFAST `ShftTilt` value; a
/// positive value raises the **downwind** end of the shaft, i.e. the rotation
/// is about `−ŷ_d`: `R_ds = R(ŷ, −ShftTilt)` (eq. C-12, coordinates.md §4).
pub fn shaft_tilt(shft_tilt: f64) -> Rot3 {
    Rot3::about_y(-shft_tilt)
}

/// `R_sa`: rotor azimuth ψ of blade 1 about `+x̂_s` (eq. C-13).
pub fn azimuth(psi: f64) -> Rot3 {
    Rot3::about_x(psi)
}

/// Azimuth offset of blade `k` (1-based) of an `n_blades` rotor relative to
/// blade 1: `2π(k − 1)/B` about `+x̂_h` (coordinates.md §2, frame `c`).
pub fn blade_azimuth_offset(k: usize, n_blades: usize) -> f64 {
    TAU * (k as f64 - 1.0) / n_blades as f64
}

/// `R_hc` of blade `k`: azimuth offset about `+x̂_h`, then precone β about the
/// intermediate `+ŷ`; positive `PreCone` tilts the blade axis `ẑ_c` towards
/// `+x̂_h` (downwind) (eq. C-14).
pub fn cone(k: usize, n_blades: usize, precone: f64) -> Rot3 {
    Rot3::about_x(blade_azimuth_offset(k, n_blades)) * Rot3::about_y(precone)
}

/// `R_cb`: blade pitch θ (OpenFAST `BlPitch`, positive towards feather). The
/// rotation is about `−ẑ_c`: `R_cb = R(ẑ, −θ)` (eq. C-15, coordinates.md §4).
pub fn pitch(theta: f64) -> Rot3 {
    Rot3::about_z(-theta)
}

/// Rotor/nacelle angles of the undeformed turbine (radians, OpenFAST signs).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TurbineAngles {
    /// Nacelle yaw γ (`NacYaw`).
    pub yaw: f64,
    /// Shaft tilt (`ShftTilt`).
    pub shaft_tilt: f64,
    /// Blade-1 azimuth ψ (`Azimuth`).
    pub azimuth: f64,
    /// Precone β_c (`PreCone`), same for all blades.
    pub precone: f64,
    /// Blade pitch θ (`BlPitch`), same for all blades.
    pub pitch: f64,
}

/// `R_is` of the undeformed turbine (no platform or tower deflection, so
/// `i = t = p`): `R_is = R_pd(γ) · R_ds(τ)` (eq. C-3).
pub fn shaft_dcm(a: &TurbineAngles) -> Rot3 {
    yaw(a.yaw) * shaft_tilt(a.shaft_tilt)
}

/// `R_ib` of blade `k` of the undeformed turbine (eq. C-3; three-bladed hub,
/// `h = a`): `R_ib = R_pd · R_ds · R_sa · R_hc · R_cb`.
pub fn blade_dcm(a: &TurbineAngles, k: usize, n_blades: usize) -> Rot3 {
    shaft_dcm(a) * azimuth(a.azimuth) * cone(k, n_blades, a.precone) * pitch(a.pitch)
}

/// Position of the rotor apex relative to the yaw-bearing/tower-top point on
/// the yaw axis at the shaft height (`Twr2Shft`), in the inertial frame:
/// `OverHang · x̂_s` (coordinates.md §4; the `OverHang` distance is measured
/// along the tilted shaft).
pub fn apex_offset(a: &TurbineAngles, overhang: f64) -> Vec3 {
    let xs = shaft_dcm(a).column(0);
    [overhang * xs[0], overhang * xs[1], overhang * xs[2]]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rotation::{cross, dot};

    const D2R: f64 = std::f64::consts::PI / 180.0;

    #[test]
    fn tilt_raises_downwind_end() {
        let xs = shaft_tilt(5.0 * D2R).column(0);
        assert!(xs[0] > 0.0 && xs[2] > 0.0);
        assert!((xs[2] - (5.0 * D2R).sin()).abs() < 1e-16);
    }

    #[test]
    fn positive_precone_is_downwind() {
        let zc = cone(1, 3, 2.5 * D2R).column(2);
        assert!((zc[0] - (2.5 * D2R).sin()).abs() < 1e-16);
        // Holds for every blade.
        for k in 1..=3 {
            assert!(cone(k, 3, 2.5 * D2R).column(2)[0] > 0.0);
        }
    }

    #[test]
    fn pitch_turns_chord_towards_wind() {
        // Blade 1 up, ψ = 0: blade moves towards −ŷ (rotation about +x̂).
        // Positive pitch rotates the trailing-edge direction ŷ_b towards +x̂
        // (downwind), lowering the angle of attack.
        let yb = pitch(10.0 * D2R).column(1);
        assert!(yb[0] > 0.0);
        let v_blade = cross([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]);
        assert!(dot(v_blade, [0.0, 1.0, 0.0]) < 0.0);
    }

    #[test]
    fn blade_dcm_is_rotation() {
        let a = TurbineAngles {
            yaw: 0.3,
            shaft_tilt: -5.0 * D2R,
            azimuth: 1.1,
            precone: -2.5 * D2R,
            pitch: 0.2,
        };
        for k in 1..=3 {
            let r = blade_dcm(&a, k, 3);
            assert!(r.orthogonality_error() < 1e-15);
            assert!((r.det() - 1.0).abs() < 1e-15);
        }
    }

    #[test]
    fn nrel5mw_apex_is_raised() {
        let a = TurbineAngles {
            shaft_tilt: -5.0 * D2R,
            ..Default::default()
        };
        let p = apex_offset(&a, -5.0191);
        assert!(p[0] < 0.0 && p[2] > 0.0);
    }
}
