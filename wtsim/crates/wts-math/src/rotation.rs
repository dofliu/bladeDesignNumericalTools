//! Three-dimensional rotations: direction cosine matrices (DCM), axis–angle
//! (Rodrigues), rotation vector (exponential / logarithmic map), unit
//! quaternions and the small-angle linearisation (REQ-NUM-002).
//!
//! Theory: `docs/theory/coordinates.md` §3 (eq. C-1, C-2) and §3.1
//! (eq. C-6 … C-10). Convention: a [`Rot3`] holding `R_jk` maps vector
//! components in frame *k* to frame *j*, `v_j = R_jk · v_k`; its *n*-th column
//! is the *n*-th unit vector of *k* expressed in *j* (eq. C-1). All rotations
//! are right-handed (positive angle = counter-clockwise looking against the
//! axis), angles in radians.

use std::fmt;
use std::ops::Mul;

/// A 3-vector of components.
pub type Vec3 = [f64; 3];
/// A 3×3 matrix, row-major: `m[row][col]`.
pub type Mat3 = [[f64; 3]; 3];

/// Errors constructing a rotation.
#[derive(Debug, Clone, PartialEq)]
pub enum RotationError {
    /// Axis has zero (or non-finite) length.
    BadAxis,
    /// A component is NaN or infinite.
    NonFinite,
    /// Matrix is not orthonormal with det = +1 within the given tolerance.
    NotRotation { orthogonality_error: f64, det: f64 },
}

impl fmt::Display for RotationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RotationError::BadAxis => write!(f, "rotation axis has zero or non-finite length"),
            RotationError::NonFinite => write!(f, "non-finite component"),
            RotationError::NotRotation {
                orthogonality_error,
                det,
            } => write!(
                f,
                "matrix is not a proper rotation (max |RᵀR − I| = {orthogonality_error:e}, det = {det})"
            ),
        }
    }
}

impl std::error::Error for RotationError {}

/// Dot product.
pub fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Cross product a × b.
pub fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Euclidean norm (overflow-safe via `hypot`).
pub fn norm(a: Vec3) -> f64 {
    a[0].hypot(a[1]).hypot(a[2])
}

/// Cross-product (skew-symmetric) matrix `[a]×` with `[a]× b = a × b`.
pub fn skew(a: Vec3) -> Mat3 {
    [[0.0, -a[2], a[1]], [a[2], 0.0, -a[0]], [-a[1], a[0], 0.0]]
}

fn mat_mul(a: &Mat3, b: &Mat3) -> Mat3 {
    let mut c = [[0.0; 3]; 3];
    for (i, row) in c.iter_mut().enumerate() {
        for (j, cij) in row.iter_mut().enumerate() {
            *cij = a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j];
        }
    }
    c
}

fn transpose(a: &Mat3) -> Mat3 {
    let mut t = [[0.0; 3]; 3];
    for (i, row) in a.iter().enumerate() {
        for (j, &v) in row.iter().enumerate() {
            t[j][i] = v;
        }
    }
    t
}

/// Determinant of a 3×3 matrix.
pub fn det(a: &Mat3) -> f64 {
    dot(a[0], cross(a[1], a[2]))
}

/// Max-norm `max |AᵀA − I|` (zero for an exactly orthogonal matrix).
pub fn orthogonality_error(a: &Mat3) -> f64 {
    let p = mat_mul(&transpose(a), a);
    let mut e = 0.0f64;
    for (i, row) in p.iter().enumerate() {
        for (j, &v) in row.iter().enumerate() {
            let id = if i == j { 1.0 } else { 0.0 };
            e = e.max((v - id).abs());
        }
    }
    e
}

/// Max-norm `max |A − B|` of two matrices.
pub fn max_abs_diff(a: &Mat3, b: &Mat3) -> f64 {
    let mut e = 0.0f64;
    for i in 0..3 {
        for j in 0..3 {
            e = e.max((a[i][j] - b[i][j]).abs());
        }
    }
    e
}

/// Small-angle linearisation `I + [θ]×` of the rotation with rotation vector θ
/// (coordinates.md eq. C-9). It is **not** orthogonal: the deviation from the
/// exact rotation is bounded by |θ|²/2 (eq. C-10), which is why it is returned
/// as a plain matrix and not as a [`Rot3`].
pub fn small_angle_matrix(theta: Vec3) -> Mat3 {
    let s = skew(theta);
    [
        [1.0, s[0][1], s[0][2]],
        [s[1][0], 1.0, s[1][2]],
        [s[2][0], s[2][1], 1.0],
    ]
}

/// A proper rotation (orthonormal, det = +1) stored as a direction cosine
/// matrix `R_jk` (coordinates.md eq. C-1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rot3 {
    m: Mat3,
}

impl Rot3 {
    /// The identity rotation.
    pub const IDENTITY: Rot3 = Rot3 {
        m: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    };

    /// Accept a matrix as a rotation after checking `max |RᵀR − I| ≤ tol` and
    /// `|det − 1| ≤ tol`. No re-orthonormalisation is performed.
    pub fn from_matrix(m: Mat3, tol: f64) -> Result<Self, RotationError> {
        if m.iter().flatten().any(|x| !x.is_finite()) {
            return Err(RotationError::NonFinite);
        }
        let oe = orthogonality_error(&m);
        let d = det(&m);
        if oe <= tol && (d - 1.0).abs() <= tol {
            Ok(Rot3 { m })
        } else {
            Err(RotationError::NotRotation {
                orthogonality_error: oe,
                det: d,
            })
        }
    }

    /// The matrix `R_jk` (row-major).
    pub fn matrix(&self) -> Mat3 {
        self.m
    }

    /// Column `n` (0-based): the *n*-th unit vector of frame *k* expressed in *j*.
    pub fn column(&self, n: usize) -> Vec3 {
        [self.m[0][n], self.m[1][n], self.m[2][n]]
    }

    /// Rotation by `angle` about the unit vector along `axis` (Rodrigues
    /// formula, coordinates.md eq. C-2):
    /// `R = I cos φ + (1 − cos φ) n̂ n̂ᵀ + sin φ [n̂]×`.
    /// `1 − cos φ` is evaluated as `2 sin²(φ/2)` to keep relative accuracy at
    /// small angles. `axis` need not be normalised.
    pub fn axis_angle(axis: Vec3, angle: f64) -> Result<Self, RotationError> {
        if !angle.is_finite() || axis.iter().any(|x| !x.is_finite()) {
            return Err(RotationError::NonFinite);
        }
        let len = norm(axis);
        if len == 0.0 || !len.is_finite() {
            return Err(RotationError::BadAxis);
        }
        let n = [axis[0] / len, axis[1] / len, axis[2] / len];
        Ok(Self::unit_axis_angle(n, angle))
    }

    fn unit_axis_angle(n: Vec3, angle: f64) -> Self {
        let (s, c) = angle.sin_cos();
        let h = (0.5 * angle).sin();
        let v = 2.0 * h * h; // 1 − cos φ
        let mut m = [[0.0; 3]; 3];
        for (i, row) in m.iter_mut().enumerate() {
            for (j, mij) in row.iter_mut().enumerate() {
                *mij = v * n[i] * n[j] + if i == j { c } else { 0.0 };
            }
        }
        let k = skew(n);
        for i in 0..3 {
            for j in 0..3 {
                m[i][j] += s * k[i][j];
            }
        }
        Rot3 { m }
    }

    /// Elementary rotation about the x axis (closed form, eq. C-3a).
    pub fn about_x(angle: f64) -> Self {
        let (s, c) = angle.sin_cos();
        Rot3 {
            m: [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]],
        }
    }

    /// Elementary rotation about the y axis (closed form, eq. C-3a).
    pub fn about_y(angle: f64) -> Self {
        let (s, c) = angle.sin_cos();
        Rot3 {
            m: [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]],
        }
    }

    /// Elementary rotation about the z axis (closed form, eq. C-3a).
    pub fn about_z(angle: f64) -> Self {
        let (s, c) = angle.sin_cos();
        Rot3 {
            m: [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]],
        }
    }

    /// Exponential map: rotation with rotation vector `phi` (axis × angle,
    /// eq. C-6). The zero vector gives the identity.
    pub fn from_rotation_vector(phi: Vec3) -> Result<Self, RotationError> {
        if phi.iter().any(|x| !x.is_finite()) {
            return Err(RotationError::NonFinite);
        }
        let a = norm(phi);
        if a == 0.0 {
            return Ok(Self::IDENTITY);
        }
        Ok(Self::unit_axis_angle(
            [phi[0] / a, phi[1] / a, phi[2] / a],
            a,
        ))
    }

    /// Logarithmic map: rotation vector with angle in [0, π] (eq. C-7).
    /// Computed through the quaternion so that it stays accurate near 0 and π,
    /// where the textbook `acos((tr R − 1)/2)` loses precision.
    pub fn to_rotation_vector(&self) -> Vec3 {
        let q = self.to_quaternion(); // q[0] ≥ 0
        let qv = [q[1], q[2], q[3]];
        let s = norm(qv);
        if s == 0.0 {
            return [0.0; 3];
        }
        let angle = 2.0 * s.atan2(q[0]);
        let f = angle / s;
        [f * qv[0], f * qv[1], f * qv[2]]
    }

    /// Rotation angle in [0, π].
    pub fn angle(&self) -> f64 {
        norm(self.to_rotation_vector())
    }

    /// Rotation from a unit quaternion `[q0, q1, q2, q3]` (scalar first,
    /// q = [cos φ/2, n̂ sin φ/2]); the input is normalised first (eq. C-8).
    pub fn from_quaternion(q: [f64; 4]) -> Result<Self, RotationError> {
        if q.iter().any(|x| !x.is_finite()) {
            return Err(RotationError::NonFinite);
        }
        let l = q[0].hypot(q[1]).hypot(q[2]).hypot(q[3]);
        if l == 0.0 || !l.is_finite() {
            return Err(RotationError::BadAxis);
        }
        let [w, x, y, z] = [q[0] / l, q[1] / l, q[2] / l, q[3] / l];
        Ok(Rot3 {
            m: [
                [
                    1.0 - 2.0 * (y * y + z * z),
                    2.0 * (x * y - w * z),
                    2.0 * (x * z + w * y),
                ],
                [
                    2.0 * (x * y + w * z),
                    1.0 - 2.0 * (x * x + z * z),
                    2.0 * (y * z - w * x),
                ],
                [
                    2.0 * (x * z - w * y),
                    2.0 * (y * z + w * x),
                    1.0 - 2.0 * (x * x + y * y),
                ],
            ],
        })
    }

    /// Unit quaternion (scalar first, q0 ≥ 0) by Shepperd's (1978) method:
    /// pick the largest of 4q0², 4q1², 4q2², 4q3² from the diagonal to avoid
    /// dividing by a small number (eq. C-8).
    pub fn to_quaternion(&self) -> [f64; 4] {
        let m = &self.m;
        let tr = m[0][0] + m[1][1] + m[2][2];
        let cand = [tr, m[0][0], m[1][1], m[2][2]];
        let mut k = 0;
        for i in 1..4 {
            if cand[i] > cand[k] {
                k = i;
            }
        }
        let mut q = match k {
            0 => {
                let r = (1.0 + tr).sqrt();
                let s = 0.5 / r;
                [
                    0.5 * r,
                    (m[2][1] - m[1][2]) * s,
                    (m[0][2] - m[2][0]) * s,
                    (m[1][0] - m[0][1]) * s,
                ]
            }
            1 => {
                let r = (1.0 + m[0][0] - m[1][1] - m[2][2]).sqrt();
                let s = 0.5 / r;
                [
                    (m[2][1] - m[1][2]) * s,
                    0.5 * r,
                    (m[0][1] + m[1][0]) * s,
                    (m[0][2] + m[2][0]) * s,
                ]
            }
            2 => {
                let r = (1.0 - m[0][0] + m[1][1] - m[2][2]).sqrt();
                let s = 0.5 / r;
                [
                    (m[0][2] - m[2][0]) * s,
                    (m[0][1] + m[1][0]) * s,
                    0.5 * r,
                    (m[1][2] + m[2][1]) * s,
                ]
            }
            _ => {
                let r = (1.0 - m[0][0] - m[1][1] + m[2][2]).sqrt();
                let s = 0.5 / r;
                [
                    (m[1][0] - m[0][1]) * s,
                    (m[0][2] + m[2][0]) * s,
                    (m[1][2] + m[2][1]) * s,
                    0.5 * r,
                ]
            }
        };
        if q[0] < 0.0 {
            q.iter_mut().for_each(|x| *x = -*x);
        }
        q
    }

    /// Inverse rotation `R_kj = R_jkᵀ` (eq. C-1).
    pub fn transpose(&self) -> Self {
        Rot3 {
            m: transpose(&self.m),
        }
    }

    /// Alias of [`Rot3::transpose`].
    pub fn inverse(&self) -> Self {
        self.transpose()
    }

    /// `v_j = R_jk · v_k`.
    pub fn apply(&self, v: Vec3) -> Vec3 {
        [dot(self.m[0], v), dot(self.m[1], v), dot(self.m[2], v)]
    }

    /// `v_k = R_jkᵀ · v_j`.
    pub fn apply_inverse(&self, v: Vec3) -> Vec3 {
        let m = &self.m;
        [
            m[0][0] * v[0] + m[1][0] * v[1] + m[2][0] * v[2],
            m[0][1] * v[0] + m[1][1] * v[1] + m[2][1] * v[2],
            m[0][2] * v[0] + m[1][2] * v[1] + m[2][2] * v[2],
        ]
    }

    /// `max |RᵀR − I|`.
    pub fn orthogonality_error(&self) -> f64 {
        orthogonality_error(&self.m)
    }

    /// Determinant (+1 for a proper rotation).
    pub fn det(&self) -> f64 {
        det(&self.m)
    }
}

/// Composition `R_ik = R_ij · R_jk` (eq. C-1).
impl Mul for Rot3 {
    type Output = Rot3;
    fn mul(self, rhs: Rot3) -> Rot3 {
        Rot3 {
            m: mat_mul(&self.m, &rhs.m),
        }
    }
}

/// `R · v`.
impl Mul<Vec3> for Rot3 {
    type Output = Vec3;
    fn mul(self, v: Vec3) -> Vec3 {
        self.apply(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::{FRAC_PI_2, PI};

    const EPS: f64 = 1e-15;

    fn axes() -> Vec<Vec3> {
        vec![
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
            [1.0, 1.0, 1.0],
            [-0.3, 0.8, 0.5],
            [2.0, -1.0, 0.25],
        ]
    }

    fn angles() -> Vec<f64> {
        vec![0.0, 1e-9, 0.1, 1.0, FRAC_PI_2, 2.5, PI - 1e-9, PI, -0.7]
    }

    #[test]
    fn rodrigues_is_proper_rotation() {
        for a in axes() {
            for &t in &angles() {
                let r = Rot3::axis_angle(a, t).unwrap();
                assert!(r.orthogonality_error() < 4.0 * EPS, "{a:?} {t}");
                assert!((r.det() - 1.0).abs() < 4.0 * EPS);
                // The axis is invariant.
                let n = norm(a);
                let u = [a[0] / n, a[1] / n, a[2] / n];
                let ru = r.apply(u);
                assert!((0..3).all(|i| (ru[i] - u[i]).abs() < 4.0 * EPS));
            }
        }
    }

    #[test]
    fn rodrigues_matches_elementary() {
        for &t in &angles() {
            let cases = [
                (Rot3::axis_angle([1.0, 0.0, 0.0], t), Rot3::about_x(t)),
                (Rot3::axis_angle([0.0, 2.0, 0.0], t), Rot3::about_y(t)),
                (Rot3::axis_angle([0.0, 0.0, 0.5], t), Rot3::about_z(t)),
            ];
            for (a, b) in cases {
                assert!(max_abs_diff(&a.unwrap().matrix(), &b.matrix()) < 2.0 * EPS);
            }
        }
    }

    #[test]
    fn right_hand_rule() {
        // +90° about z takes x̂ to ŷ.
        let v = Rot3::about_z(FRAC_PI_2).apply([1.0, 0.0, 0.0]);
        assert!((v[0]).abs() < EPS && (v[1] - 1.0).abs() < EPS && v[2].abs() < EPS);
        // +90° about x takes ŷ to ẑ; about y takes ẑ to x̂.
        let v = Rot3::about_x(FRAC_PI_2).apply([0.0, 1.0, 0.0]);
        assert!((v[2] - 1.0).abs() < EPS);
        let v = Rot3::about_y(FRAC_PI_2).apply([0.0, 0.0, 1.0]);
        assert!((v[0] - 1.0).abs() < EPS);
    }

    #[test]
    fn composition_and_inverse() {
        for a in axes() {
            let r1 = Rot3::axis_angle(a, 0.4).unwrap();
            let r2 = Rot3::axis_angle(a, 1.3).unwrap();
            let r12 = Rot3::axis_angle(a, 1.7).unwrap();
            assert!(max_abs_diff(&(r1 * r2).matrix(), &r12.matrix()) < 4.0 * EPS);
            let inv = Rot3::axis_angle(a, -0.4).unwrap();
            assert!(max_abs_diff(&r1.transpose().matrix(), &inv.matrix()) < 4.0 * EPS);
            let id = r1 * r1.inverse();
            assert!(max_abs_diff(&id.matrix(), &Rot3::IDENTITY.matrix()) < 4.0 * EPS);
            let v = [0.3, -2.0, 5.0];
            let back = r2.apply_inverse(r2 * v);
            assert!((0..3).all(|i| (back[i] - v[i]).abs() < 1e-14));
        }
    }

    #[test]
    fn rotation_vector_round_trip() {
        for a in axes() {
            for &t in &[1e-12, 1e-6, 0.3, 2.0, PI - 1e-6, PI - 1e-12] {
                let n = norm(a);
                let phi = [a[0] / n * t, a[1] / n * t, a[2] / n * t];
                let r = Rot3::from_rotation_vector(phi).unwrap();
                let back = r.to_rotation_vector();
                let err = norm([back[0] - phi[0], back[1] - phi[1], back[2] - phi[2]]);
                // Near π the axis is ill-conditioned by ~ε/(π − θ); compare matrices too.
                let rb = Rot3::from_rotation_vector(back).unwrap();
                assert!(
                    max_abs_diff(&r.matrix(), &rb.matrix()) < 8.0 * EPS,
                    "{a:?} {t}"
                );
                if t < 3.0 {
                    assert!(err <= 4.0 * EPS * t.max(1e-300) + 1e-30, "{a:?} {t} {err}");
                }
            }
        }
        assert_eq!(Rot3::IDENTITY.to_rotation_vector(), [0.0; 3]);
        assert!((Rot3::about_y(PI).angle() - PI).abs() < EPS);
    }

    #[test]
    fn quaternion_round_trip() {
        for a in axes() {
            for &t in &angles() {
                let r = Rot3::axis_angle(a, t).unwrap();
                let q = r.to_quaternion();
                assert!(q[0] >= 0.0);
                let l = q.iter().map(|x| x * x).sum::<f64>();
                assert!((l - 1.0).abs() < 4.0 * EPS);
                let r2 = Rot3::from_quaternion(q).unwrap();
                assert!(max_abs_diff(&r.matrix(), &r2.matrix()) < 4.0 * EPS);
            }
        }
    }

    #[test]
    fn small_angle_error_bound() {
        for a in axes() {
            for &t in &[1e-4, 1e-3, 1e-2, 0.1] {
                let n = norm(a);
                let th = [a[0] / n * t, a[1] / n * t, a[2] / n * t];
                let e = max_abs_diff(
                    &small_angle_matrix(th),
                    &Rot3::from_rotation_vector(th).unwrap().matrix(),
                );
                assert!(e <= 0.5 * t * t * (1.0 + 1e-9), "{t} {e}");
            }
        }
    }

    #[test]
    fn from_matrix_checks() {
        assert!(Rot3::from_matrix(Rot3::about_x(0.3).matrix(), 1e-12).is_ok());
        let reflect = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0]];
        assert!(matches!(
            Rot3::from_matrix(reflect, 1e-12),
            Err(RotationError::NotRotation { .. })
        ));
        assert_eq!(Rot3::axis_angle([0.0; 3], 1.0), Err(RotationError::BadAxis));
        assert_eq!(
            Rot3::axis_angle([1.0, 0.0, 0.0], f64::NAN),
            Err(RotationError::NonFinite)
        );
    }
}
