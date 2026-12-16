//! One- and two-dimensional interpolation with explicit extrapolation
//! behaviour (REQ-NUM-001).
//!
//! Theory and references: `docs/theory/numerics.md`
//! * §1.1 piecewise linear interpolation, eq. N-1;
//! * §1.2 PCHIP: cubic Hermite form (eq. N-2), interior slopes by the weighted
//!   harmonic mean of Fritsch & Butland (1984) / Brodlie (1980) (eq. N-3),
//!   shape-preserving one-sided end slopes (Moler 2004, §3.4) (eq. N-4);
//! * §1.3 extrapolation modes (eq. N-5);
//! * §2 bilinear interpolation on a rectilinear grid (eq. N-6).

use std::fmt;

/// Interpolation method for [`Interp1`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// Piecewise linear (C0), eq. N-1.
    Linear,
    /// Piecewise cubic Hermite with Fritsch–Butland slopes (C1, monotonicity
    /// preserving), eqs. N-2 – N-4.
    Pchip,
}

/// Behaviour for query points outside `[x_first, x_last]` (eq. N-5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Extrapolate {
    /// Return [`InterpError::OutOfRange`].
    Error,
    /// Hold the end value: f(x) = y_first for x < x_first, y_last for x > x_last.
    Clamp,
    /// Continue with a straight line through the end point. The slope is the
    /// end segment's slope for [`Method::Linear`] and the end node slope d₀ / dₙ₋₁
    /// for [`Method::Pchip`], so the extension is C1 for PCHIP.
    Linear,
}

/// Errors from constructing or evaluating an interpolant.
#[derive(Debug, Clone, PartialEq)]
pub enum InterpError {
    /// Fewer than two nodes on an axis.
    TooFewPoints(usize),
    /// Node and value arrays have different lengths.
    LengthMismatch { expected: usize, got: usize },
    /// Abscissae must be strictly increasing; violated between `index-1` and `index`.
    NotStrictlyIncreasing { index: usize },
    /// A node or value is NaN or infinite.
    NonFinite { index: usize },
    /// The query point is NaN.
    NanQuery,
    /// Query outside the table with [`Extrapolate::Error`].
    OutOfRange { x: f64, lo: f64, hi: f64 },
}

impl fmt::Display for InterpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            InterpError::TooFewPoints(n) => write!(f, "need at least 2 nodes, got {n}"),
            InterpError::LengthMismatch { expected, got } => {
                write!(f, "expected {expected} values, got {got}")
            }
            InterpError::NotStrictlyIncreasing { index } => {
                write!(f, "abscissae not strictly increasing at index {index}")
            }
            InterpError::NonFinite { index } => write!(f, "non-finite data at index {index}"),
            InterpError::NanQuery => write!(f, "query point is NaN"),
            InterpError::OutOfRange { x, lo, hi } => {
                write!(f, "query {x} outside table range [{lo}, {hi}]")
            }
        }
    }
}

impl std::error::Error for InterpError {}

fn check_axis(x: &[f64]) -> Result<(), InterpError> {
    if x.len() < 2 {
        return Err(InterpError::TooFewPoints(x.len()));
    }
    if let Some(i) = x.iter().position(|v| !v.is_finite()) {
        return Err(InterpError::NonFinite { index: i });
    }
    if let Some(i) = (1..x.len()).find(|&i| x[i] <= x[i - 1]) {
        return Err(InterpError::NotStrictlyIncreasing { index: i });
    }
    Ok(())
}

/// Index k of the segment [x_k, x_{k+1}] used for `xq` (end segments for
/// points outside the table). `x` has at least two strictly increasing nodes.
fn segment(x: &[f64], xq: f64) -> usize {
    let p = x.partition_point(|&v| v <= xq);
    p.saturating_sub(1).min(x.len() - 2)
}

/// Where a query lies relative to an axis after applying the extrapolation mode.
enum Located {
    /// Inside the table (or extrapolated linearly): segment index and the
    /// (possibly clamped) coordinate.
    At(usize, f64),
    Below,
    Above,
}

fn locate(x: &[f64], xq: f64, mode: Extrapolate) -> Result<Located, InterpError> {
    if xq.is_nan() {
        return Err(InterpError::NanQuery);
    }
    let (lo, hi) = (x[0], x[x.len() - 1]);
    if xq < lo || xq > hi {
        match mode {
            Extrapolate::Error => return Err(InterpError::OutOfRange { x: xq, lo, hi }),
            Extrapolate::Clamp => {
                return Ok(if xq < lo {
                    Located::Below
                } else {
                    Located::Above
                })
            }
            Extrapolate::Linear => {}
        }
    }
    Ok(Located::At(segment(x, xq), xq))
}

/// 1-D interpolant y(x) over strictly increasing nodes (REQ-NUM-001).
#[derive(Debug, Clone)]
pub struct Interp1 {
    x: Vec<f64>,
    y: Vec<f64>,
    /// Node slopes (PCHIP only; empty for linear).
    d: Vec<f64>,
    method: Method,
    extrap: Extrapolate,
}

impl Interp1 {
    /// Build an interpolant. `x` must be finite and strictly increasing with
    /// at least two nodes; `y` must be finite and have the same length.
    pub fn new(
        x: Vec<f64>,
        y: Vec<f64>,
        method: Method,
        extrap: Extrapolate,
    ) -> Result<Self, InterpError> {
        check_axis(&x)?;
        if y.len() != x.len() {
            return Err(InterpError::LengthMismatch {
                expected: x.len(),
                got: y.len(),
            });
        }
        if let Some(i) = y.iter().position(|v| !v.is_finite()) {
            return Err(InterpError::NonFinite { index: i });
        }
        let d = match method {
            Method::Linear => Vec::new(),
            Method::Pchip => pchip_slopes(&x, &y),
        };
        Ok(Interp1 {
            x,
            y,
            d,
            method,
            extrap,
        })
    }

    pub fn x(&self) -> &[f64] {
        &self.x
    }

    pub fn y(&self) -> &[f64] {
        &self.y
    }

    /// PCHIP node slopes dₖ (eqs. N-3, N-4); empty for [`Method::Linear`].
    pub fn slopes(&self) -> &[f64] {
        &self.d
    }

    pub fn method(&self) -> Method {
        self.method
    }

    /// Evaluate at `xq`.
    pub fn eval(&self, xq: f64) -> Result<f64, InterpError> {
        let n = self.x.len();
        let k = match locate(&self.x, xq, self.extrap)? {
            Located::Below => return Ok(self.y[0]),
            Located::Above => return Ok(self.y[n - 1]),
            Located::At(k, _) => k,
        };
        // Linear extension beyond the ends (eq. N-5, mode Linear).
        if self.method == Method::Pchip {
            if xq < self.x[0] {
                return Ok(self.y[0] + self.d[0] * (xq - self.x[0]));
            }
            if xq > self.x[n - 1] {
                return Ok(self.y[n - 1] + self.d[n - 1] * (xq - self.x[n - 1]));
            }
        }
        let (x0, x1, y0, y1) = (self.x[k], self.x[k + 1], self.y[k], self.y[k + 1]);
        let h = x1 - x0;
        let t = (xq - x0) / h;
        Ok(match self.method {
            // eq. N-1 (also the linear extension of the end segment)
            Method::Linear => y0 + t * (y1 - y0),
            // eq. N-2: cubic Hermite basis on [x_k, x_{k+1}]
            // eq. N-2 in increment form (h00 = 1 − h01), so a constant
            // segment (Δy = 0, d = 0) evaluates to y0 exactly in floating point.
            Method::Pchip => {
                let s = 1.0 - t;
                let h10 = t * s * s;
                let h01 = t * t * (3.0 - 2.0 * t);
                let h11 = -t * t * s;
                y0 + (y1 - y0) * h01 + h * (h10 * self.d[k] + h11 * self.d[k + 1])
            }
        })
    }

    /// Evaluate at many points.
    pub fn eval_many(&self, xq: &[f64]) -> Result<Vec<f64>, InterpError> {
        xq.iter().map(|&v| self.eval(v)).collect()
    }
}

/// PCHIP node slopes. Interior: weighted harmonic mean of the adjacent secant
/// slopes, zero at local extrema (eq. N-3, Fritsch & Butland 1984; Brodlie
/// 1980). Ends: shape-preserving one-sided three-point formula (eq. N-4,
/// Moler 2004 §3.4). Two nodes: the secant slope at both ends.
fn pchip_slopes(x: &[f64], y: &[f64]) -> Vec<f64> {
    let n = x.len();
    let h: Vec<f64> = x.windows(2).map(|w| w[1] - w[0]).collect();
    let del: Vec<f64> = (0..n - 1).map(|k| (y[k + 1] - y[k]) / h[k]).collect();
    if n == 2 {
        return vec![del[0], del[0]];
    }
    let mut d = vec![0.0; n];
    for k in 1..n - 1 {
        let (a, b) = (del[k - 1], del[k]);
        if a * b > 0.0 {
            let w1 = 2.0 * h[k] + h[k - 1];
            let w2 = h[k] + 2.0 * h[k - 1];
            d[k] = (w1 + w2) / (w1 / a + w2 / b);
        }
    }
    d[0] = end_slope(h[0], h[1], del[0], del[1]);
    d[n - 1] = end_slope(h[n - 2], h[n - 3], del[n - 2], del[n - 3]);
    d
}

/// Eq. N-4: one-sided slope at an end node from the end interval (h1, δ1) and
/// its neighbour (h2, δ2), limited so the end piece stays shape preserving.
fn end_slope(h1: f64, h2: f64, del1: f64, del2: f64) -> f64 {
    let d = ((2.0 * h1 + h2) * del1 - h1 * del2) / (h1 + h2);
    if d * del1 <= 0.0 {
        0.0
    } else if del1 * del2 < 0.0 && d.abs() > (3.0 * del1).abs() {
        3.0 * del1
    } else {
        d
    }
}

/// Bilinear interpolant z(x, y) on a rectilinear grid (eq. N-6, REQ-NUM-001).
/// The same [`Extrapolate`] mode applies independently on each axis.
#[derive(Debug, Clone)]
pub struct Bilinear {
    x: Vec<f64>,
    y: Vec<f64>,
    /// Row-major values: z[i * ny + j] = f(x_i, y_j).
    z: Vec<f64>,
    extrap: Extrapolate,
}

impl Bilinear {
    pub fn new(
        x: Vec<f64>,
        y: Vec<f64>,
        z: Vec<f64>,
        extrap: Extrapolate,
    ) -> Result<Self, InterpError> {
        check_axis(&x)?;
        check_axis(&y)?;
        let expected = x.len() * y.len();
        if z.len() != expected {
            return Err(InterpError::LengthMismatch {
                expected,
                got: z.len(),
            });
        }
        if let Some(i) = z.iter().position(|v| !v.is_finite()) {
            return Err(InterpError::NonFinite { index: i });
        }
        Ok(Bilinear { x, y, z, extrap })
    }

    fn axis(v: &[f64], q: f64, mode: Extrapolate) -> Result<(usize, f64), InterpError> {
        let n = v.len();
        Ok(match locate(v, q, mode)? {
            Located::Below => (0, 0.0),
            Located::Above => (n - 2, 1.0),
            Located::At(k, q) => (k, (q - v[k]) / (v[k + 1] - v[k])),
        })
    }

    pub fn eval(&self, xq: f64, yq: f64) -> Result<f64, InterpError> {
        let (i, tx) = Self::axis(&self.x, xq, self.extrap)?;
        let (j, ty) = Self::axis(&self.y, yq, self.extrap)?;
        let ny = self.y.len();
        let z = |a: usize, b: usize| self.z[a * ny + b];
        Ok((1.0 - tx) * (1.0 - ty) * z(i, j)
            + tx * (1.0 - ty) * z(i + 1, j)
            + (1.0 - tx) * ty * z(i, j + 1)
            + tx * ty * z(i + 1, j + 1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lin(x: &[f64], y: &[f64], e: Extrapolate) -> Interp1 {
        Interp1::new(x.to_vec(), y.to_vec(), Method::Linear, e).unwrap()
    }

    fn pchip(x: &[f64], y: &[f64], e: Extrapolate) -> Interp1 {
        Interp1::new(x.to_vec(), y.to_vec(), Method::Pchip, e).unwrap()
    }

    #[test]
    fn rejects_bad_tables() {
        let m = Method::Linear;
        let e = Extrapolate::Error;
        assert_eq!(
            Interp1::new(vec![1.0], vec![1.0], m, e).unwrap_err(),
            InterpError::TooFewPoints(1)
        );
        assert_eq!(
            Interp1::new(vec![0.0, 1.0], vec![1.0], m, e).unwrap_err(),
            InterpError::LengthMismatch {
                expected: 2,
                got: 1
            }
        );
        assert_eq!(
            Interp1::new(vec![0.0, 1.0, 1.0], vec![0.0; 3], m, e).unwrap_err(),
            InterpError::NotStrictlyIncreasing { index: 2 }
        );
        assert_eq!(
            Interp1::new(vec![0.0, f64::NAN], vec![0.0; 2], m, e).unwrap_err(),
            InterpError::NonFinite { index: 1 }
        );
        assert_eq!(
            Interp1::new(vec![0.0, 1.0], vec![0.0, f64::INFINITY], m, e).unwrap_err(),
            InterpError::NonFinite { index: 1 }
        );
    }

    #[test]
    fn linear_hits_nodes_and_midpoints() {
        let f = lin(&[0.0, 1.0, 3.0], &[1.0, 3.0, -1.0], Extrapolate::Error);
        assert_eq!(f.eval(0.0).unwrap(), 1.0);
        assert_eq!(f.eval(1.0).unwrap(), 3.0);
        assert_eq!(f.eval(3.0).unwrap(), -1.0);
        assert_eq!(f.eval(0.5).unwrap(), 2.0);
        assert_eq!(f.eval(2.0).unwrap(), 1.0);
    }

    #[test]
    fn extrapolation_modes() {
        let x = [0.0, 1.0, 2.0];
        let y = [0.0, 1.0, 3.0];
        let e = lin(&x, &y, Extrapolate::Error);
        assert!(matches!(e.eval(-0.1), Err(InterpError::OutOfRange { .. })));
        assert!(matches!(e.eval(2.1), Err(InterpError::OutOfRange { .. })));
        assert_eq!(e.eval(f64::NAN), Err(InterpError::NanQuery));
        let c = lin(&x, &y, Extrapolate::Clamp);
        assert_eq!(c.eval(-5.0).unwrap(), 0.0);
        assert_eq!(c.eval(9.0).unwrap(), 3.0);
        let l = lin(&x, &y, Extrapolate::Linear);
        assert!((l.eval(-1.0).unwrap() + 1.0).abs() < 1e-15);
        assert!((l.eval(3.0).unwrap() - 5.0).abs() < 1e-15);
        // PCHIP linear extension uses the end node slope.
        let p = pchip(&x, &y, Extrapolate::Linear);
        let d = p.slopes().to_vec();
        assert!((p.eval(3.0).unwrap() - (3.0 + d[2])).abs() < 1e-14);
        assert!((p.eval(-1.0).unwrap() - (0.0 - d[0])).abs() < 1e-14);
        let pc = pchip(&x, &y, Extrapolate::Clamp);
        assert_eq!(pc.eval(-1.0).unwrap(), 0.0);
        assert_eq!(pc.eval(4.0).unwrap(), 3.0);
    }

    #[test]
    fn pchip_reproduces_affine_data() {
        let x = [0.0, 0.3, 1.1, 1.2, 2.5, 4.0];
        let y: Vec<f64> = x.iter().map(|v| 2.0 - 0.7 * v).collect();
        let p = pchip(&x, &y, Extrapolate::Linear);
        for d in p.slopes() {
            assert!((d + 0.7).abs() < 1e-14);
        }
        for i in 0..=100 {
            let q = -1.0 + 6.0 * i as f64 / 100.0;
            assert!((p.eval(q).unwrap() - (2.0 - 0.7 * q)).abs() < 1e-13);
        }
    }

    #[test]
    fn pchip_two_points_is_linear() {
        let p = pchip(&[1.0, 3.0], &[2.0, 6.0], Extrapolate::Error);
        assert_eq!(p.slopes(), &[2.0, 2.0]);
        assert!((p.eval(2.0).unwrap() - 4.0).abs() < 1e-15);
    }

    #[test]
    fn pchip_is_c1_and_interpolates() {
        let x = [0.0, 1.0, 1.5, 3.0, 4.0];
        let y = [0.0, 0.8, 0.9, 2.5, 2.6];
        let p = pchip(&x, &y, Extrapolate::Error);
        for (xi, yi) in x.iter().zip(&y) {
            assert!((p.eval(*xi).unwrap() - yi).abs() < 1e-15);
        }
        // One-sided finite-difference derivatives agree at interior nodes.
        let h = 1e-7;
        for (k, &xk) in x.iter().enumerate().take(x.len() - 1).skip(1) {
            let dl = (p.eval(xk).unwrap() - p.eval(xk - h).unwrap()) / h;
            let dr = (p.eval(xk + h).unwrap() - p.eval(xk).unwrap()) / h;
            assert!((dl - dr).abs() < 1e-5, "node {k}: {dl} vs {dr}");
            assert!((dl - p.slopes()[k]).abs() < 1e-5);
        }
    }

    #[test]
    fn pchip_preserves_monotonicity_and_extrema() {
        // Step-like monotone data: a cubic spline would overshoot here.
        let x = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0];
        let y = [0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
        let p = pchip(&x, &y, Extrapolate::Error);
        let mut prev = p.eval(0.0).unwrap();
        for i in 1..=500 {
            let v = p.eval(5.0 * i as f64 / 500.0).unwrap();
            assert!(v >= prev - 1e-15, "not monotone");
            assert!((-1e-15..=1.0 + 1e-15).contains(&v), "overshoot {v}");
            prev = v;
        }
        // Local extremum in the data gets a zero slope.
        let q = pchip(&[0.0, 1.0, 2.0], &[0.0, 1.0, 0.0], Extrapolate::Error);
        assert_eq!(q.slopes()[1], 0.0);
        assert!(q.eval(0.5).unwrap() <= 1.0 && q.eval(1.5).unwrap() <= 1.0);
    }

    #[test]
    fn pchip_constant_segment_is_exact() {
        // Rounding in the Hermite basis must not create ulp-level wiggles
        // (found by VV-NUM-001 before the increment form of eq. N-2).
        let p = pchip(
            &[0.0, 0.8, 3.0, 4.5, 7.0],
            &[0.0, 0.9, 1.0, 1.0, 3.0],
            Extrapolate::Error,
        );
        for i in 0..=1000 {
            let q = 3.0 + 1.5 * i as f64 / 1000.0;
            assert_eq!(p.eval(q).unwrap(), 1.0);
        }
    }

    #[test]
    fn end_slope_limiter() {
        // d has opposite sign to δ1 → 0
        assert_eq!(end_slope(1.0, 1.0, 1.0, 5.0), 0.0);
        // δ1, δ2 differ in sign and |d| > 3|δ1| → 3 δ1
        assert_eq!(end_slope(1.0, 0.1, 1.0, -30.0), 3.0);
        // unlimited
        assert!((end_slope(1.0, 1.0, 2.0, 1.0) - 2.5).abs() < 1e-15);
    }

    #[test]
    fn bilinear_reproduces_bilinear_function() {
        let f = |x: f64, y: f64| 1.0 + 2.0 * x - 3.0 * y + 0.5 * x * y;
        let xs = vec![0.0, 0.5, 2.0, 3.0];
        let ys = vec![-1.0, 0.0, 4.0];
        let z: Vec<f64> = xs
            .iter()
            .flat_map(|&x| ys.iter().map(move |&y| f(x, y)))
            .collect();
        let b = Bilinear::new(xs, ys, z.clone(), Extrapolate::Linear).unwrap();
        for i in 0..=20 {
            for j in 0..=20 {
                let (x, y) = (-0.5 + 4.0 * i as f64 / 20.0, -2.0 + 7.0 * j as f64 / 20.0);
                assert!((b.eval(x, y).unwrap() - f(x, y)).abs() < 1e-12);
            }
        }
        let bc = Bilinear::new(
            vec![0.0, 1.0],
            vec![0.0, 1.0],
            vec![0.0, 1.0, 2.0, 3.0],
            Extrapolate::Clamp,
        )
        .unwrap();
        assert_eq!(bc.eval(-1.0, 5.0).unwrap(), 1.0);
        assert_eq!(bc.eval(5.0, -1.0).unwrap(), 2.0);
        let be = Bilinear::new(
            vec![0.0, 1.0],
            vec![0.0, 1.0],
            vec![0.0; 4],
            Extrapolate::Error,
        )
        .unwrap();
        assert!(be.eval(0.5, 1.5).is_err());
        assert!(Bilinear::new(
            vec![0.0, 1.0],
            vec![0.0, 1.0],
            vec![0.0; 3],
            Extrapolate::Error
        )
        .is_err());
    }
}
