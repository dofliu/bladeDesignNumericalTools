//! WTSim numerical foundations.
//!
//! * [`interp`]: 1-D linear and PCHIP (shape-preserving piecewise cubic Hermite)
//!   interpolation and 2-D bilinear interpolation with explicit extrapolation
//!   behaviour (REQ-NUM-001, theory: `docs/theory/numerics.md` §1–§2).
//! * [`roots`]: bracketing root finder after Brent (1973) (REQ-NUM-004,
//!   theory: `docs/theory/numerics.md` §3).
//! * [`rotation`]: direction cosine matrices, Rodrigues axis–angle, rotation
//!   vector, unit quaternions, small-angle linearisation (REQ-NUM-002,
//!   theory: `docs/theory/coordinates.md` §3).
//! * [`frames`]: the OpenFAST/WTSim frame chain of the undeformed turbine
//!   (yaw, tilt, azimuth, cone, pitch; coordinates.md §3–§4).

pub mod frames;
pub mod interp;
pub mod roots;
pub mod rotation;

pub use interp::{Bilinear, Extrapolate, Interp1, InterpError, Method};
pub use roots::{brent, BrentOptions, Root, RootError};
pub use rotation::{Mat3, Rot3, RotationError, Vec3};
