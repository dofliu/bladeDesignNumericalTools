//! WTSim input/output.
//!
//! * [`fast_out`]: OpenFAST-compatible tabular output (`.out` text, `.outb` binary),
//!   used to read code-to-code reference results (e.g. OpenFAST r-test baselines)
//!   and to write WTSim results in a format existing post-processors understand.
//! * [`fast_input`]: minimal reader for OpenFAST-style `value  Key  - description`
//!   input files.

pub mod fast_input;
pub mod fast_out;

pub use fast_out::{
    format_out_text, format_outb, parse_out_text, parse_outb, read_out_text, read_outb,
    BinaryFormat, OutError, TimeSeries,
};
