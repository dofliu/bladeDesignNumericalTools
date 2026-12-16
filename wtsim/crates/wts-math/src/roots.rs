//! Bracketing root finder (REQ-NUM-004).
//!
//! Brent's method (Brent 1973, *Algorithms for Minimization without
//! Derivatives*, ch. 4; see also Press et al. 2007 §9.3): keeps a bracket
//! [b, c] with f(b)·f(c) ≤ 0 and at every step chooses between inverse
//! quadratic interpolation, the secant step and bisection, so convergence is
//! superlinear for smooth f and never slower than about bisection squared.
//! Independent implementation from the published algorithm description;
//! theory: `docs/theory/numerics.md` §3 (eqs. N-7 – N-9).

use std::fmt;

/// Stopping and safety parameters.
#[derive(Debug, Clone, Copy)]
pub struct BrentOptions {
    /// Absolute tolerance on x (the `t` of Brent 1973).
    pub xtol: f64,
    /// Relative tolerance on x; the bracket stops shrinking at
    /// `rtol·|b| + xtol/2` (eq. N-9). Brent uses 2ε (machine epsilon).
    pub rtol: f64,
    /// Maximum number of iterations (function evaluations after the two
    /// initial ones).
    pub max_iter: usize,
}

impl Default for BrentOptions {
    fn default() -> Self {
        BrentOptions {
            xtol: 1e-12,
            rtol: 2.0 * f64::EPSILON,
            max_iter: 200,
        }
    }
}

/// A converged root.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Root {
    pub x: f64,
    pub fx: f64,
    /// Iterations performed (one function evaluation each).
    pub iterations: usize,
    /// Total function evaluations, including the two at the bracket ends.
    pub evaluations: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum RootError {
    /// a, b not finite or a == b.
    InvalidInterval { a: f64, b: f64 },
    /// f(a) and f(b) have the same sign.
    NotBracketed { fa: f64, fb: f64 },
    /// f returned NaN or ±∞ at x.
    NonFinite { x: f64 },
    /// Did not meet the tolerance within `max_iter`; best estimate returned.
    MaxIterations { x: f64, iterations: usize },
}

impl fmt::Display for RootError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RootError::InvalidInterval { a, b } => write!(f, "invalid interval [{a}, {b}]"),
            RootError::NotBracketed { fa, fb } => {
                write!(f, "root not bracketed: f(a) = {fa}, f(b) = {fb}")
            }
            RootError::NonFinite { x } => write!(f, "function not finite at x = {x}"),
            RootError::MaxIterations { x, iterations } => {
                write!(f, "no convergence after {iterations} iterations (x = {x})")
            }
        }
    }
}

impl std::error::Error for RootError {}

/// Find a root of `f` in [a, b] given f(a)·f(b) ≤ 0 (REQ-NUM-004).
///
/// Returns the endpoint of the final bracket with the smaller |f|; the
/// bracket width at exit is at most `2·(rtol·|x| + xtol/2)` (eq. N-9).
pub fn brent<F: FnMut(f64) -> f64>(
    mut f: F,
    a: f64,
    b: f64,
    opts: BrentOptions,
) -> Result<Root, RootError> {
    if !a.is_finite() || !b.is_finite() || a == b {
        return Err(RootError::InvalidInterval { a, b });
    }
    let mut eval = |x: f64| {
        let v = f(x);
        if v.is_nan() || v.is_infinite() {
            Err(RootError::NonFinite { x })
        } else {
            Ok(v)
        }
    };
    let (mut a, mut b) = (a, b);
    let mut fa = eval(a)?;
    let mut fb = eval(b)?;
    let mut evaluations = 2;
    let done = |x, fx, it, ev| {
        Ok(Root {
            x,
            fx,
            iterations: it,
            evaluations: ev,
        })
    };
    if fa == 0.0 {
        return done(a, fa, 0, evaluations);
    }
    if fb == 0.0 {
        return done(b, fb, 0, evaluations);
    }
    if fa.signum() == fb.signum() {
        return Err(RootError::NotBracketed { fa, fb });
    }

    // b: best estimate; a: previous b; c: contrapoint with f(c)·f(b) < 0.
    let (mut c, mut fc) = (a, fa);
    let mut d = b - a; // last step
    let mut e = d; // step before last
    let mut iterations = 0;
    loop {
        if fb.signum() == fc.signum() {
            c = a;
            fc = fa;
            d = b - a;
            e = d;
        }
        if fc.abs() < fb.abs() {
            a = b;
            b = c;
            c = a;
            fa = fb;
            fb = fc;
            fc = fa;
        }
        let tol = opts.rtol * b.abs() + 0.5 * opts.xtol; // eq. N-9
        let m = 0.5 * (c - b);
        if m.abs() <= tol || fb == 0.0 {
            return done(b, fb, iterations, evaluations);
        }
        if iterations >= opts.max_iter {
            return Err(RootError::MaxIterations { x: b, iterations });
        }
        if e.abs() < tol || fa.abs() <= fb.abs() {
            // Previous step too small or not decreasing |f|: bisect.
            d = m;
            e = m;
        } else {
            let s = fb / fa;
            let (mut p, mut q);
            if a == c {
                // Secant (linear interpolation), eq. N-7.
                p = 2.0 * m * s;
                q = 1.0 - s;
            } else {
                // Inverse quadratic interpolation through a, b, c, eq. N-8.
                let qa = fa / fc;
                let r = fb / fc;
                p = s * (2.0 * m * qa * (qa - r) - (b - a) * (r - 1.0));
                q = (qa - 1.0) * (r - 1.0) * (s - 1.0);
            }
            if p > 0.0 {
                q = -q;
            } else {
                p = -p;
            }
            // Accept the interpolated step only if it falls well inside the
            // bracket and shrinks faster than half the step before last.
            if 2.0 * p < (3.0 * m * q - (tol * q).abs()).min((e * q).abs()) {
                e = d;
                d = p / q;
            } else {
                d = m;
                e = m;
            }
        }
        a = b;
        fa = fb;
        b += if d.abs() > tol { d } else { tol.copysign(m) };
        fb = eval(b)?;
        evaluations += 1;
        iterations += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts(xtol: f64) -> BrentOptions {
        BrentOptions {
            xtol,
            ..Default::default()
        }
    }

    #[test]
    fn sqrt2() {
        let r = brent(|x| x * x - 2.0, 0.0, 2.0, opts(1e-15)).unwrap();
        assert!((r.x - 2f64.sqrt()).abs() < 4e-15, "{r:?}");
        assert!(r.iterations < 15);
    }

    #[test]
    fn bracket_order_does_not_matter() {
        let r1 = brent(|x| x.cos(), 1.0, 2.0, opts(1e-14)).unwrap();
        let r2 = brent(|x| x.cos(), 2.0, 1.0, opts(1e-14)).unwrap();
        let pi2 = std::f64::consts::FRAC_PI_2;
        assert!((r1.x - pi2).abs() < 1e-14 && (r2.x - pi2).abs() < 1e-14);
    }

    #[test]
    fn endpoint_root() {
        let r = brent(|x| x - 1.0, 1.0, 3.0, opts(1e-12)).unwrap();
        assert_eq!((r.x, r.iterations, r.evaluations), (1.0, 0, 2));
    }

    #[test]
    fn errors() {
        assert!(matches!(
            brent(|x| x * x + 1.0, -1.0, 1.0, opts(1e-12)),
            Err(RootError::NotBracketed { .. })
        ));
        assert!(matches!(
            brent(|x| x, 1.0, 1.0, opts(1e-12)),
            Err(RootError::InvalidInterval { .. })
        ));
        assert!(matches!(
            brent(|x| x, f64::NAN, 1.0, opts(1e-12)),
            Err(RootError::InvalidInterval { .. })
        ));
        assert!(matches!(
            brent(
                |x| if x > 0.5 { f64::NAN } else { x - 0.7 },
                0.0,
                1.0,
                opts(1e-12)
            ),
            Err(RootError::NonFinite { .. })
        ));
        let o = BrentOptions {
            max_iter: 2,
            ..opts(1e-15)
        };
        assert!(matches!(
            brent(|x| x.powi(9) - 1e-9, -1.0, 4.0, o),
            Err(RootError::MaxIterations { iterations: 2, .. })
        ));
    }

    #[test]
    fn discontinuous_sign_change_is_bracketed() {
        // Not a root but a sign change: Brent must still converge to the jump
        // within tolerance (guaranteed by the bisection fallback).
        let r = brent(|x| if x < 0.3 { -1.0 } else { 1.0 }, 0.0, 1.0, opts(1e-10)).unwrap();
        assert!((r.x - 0.3).abs() < 1e-10);
        assert!(r.iterations <= 60);
    }

    #[test]
    fn hard_flat_function_stays_near_bisection_cost() {
        // f = x^9 is very flat around its root; worst case for interpolation.
        let r = brent(|x| x.powi(9), -1.0, 1.1, opts(1e-12)).unwrap();
        assert!(r.x.abs() < 1e-12, "{r:?}");
        // Brent (1973) bounds the cost by ~ (log2((b-a)/tol))^2; bisection
        // would need ~41 steps here. Check it stays within a small multiple.
        assert!(r.iterations < 4 * 41, "{}", r.iterations);
    }
}
