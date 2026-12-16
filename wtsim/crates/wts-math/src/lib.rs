//! WTSim numerical foundations.
//!
//! * [`interp`]: 1-D linear and PCHIP (shape-preserving piecewise cubic Hermite)
//!   interpolation and 2-D bilinear interpolation with explicit extrapolation
//!   behaviour (REQ-NUM-001, theory: `docs/theory/numerics.md` §1–§2).
//! * [`roots`]: bracketing root finder after Brent (1973) (REQ-NUM-004,
//!   theory: `docs/theory/numerics.md` §3).

pub mod interp;
pub mod roots;

pub use interp::{Bilinear, Extrapolate, Interp1, InterpError, Method};
pub use roots::{brent, BrentOptions, Root, RootError};
