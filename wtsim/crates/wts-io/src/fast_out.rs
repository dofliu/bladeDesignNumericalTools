//! Readers and writers for OpenFAST tabular time-series output.
//!
//! Two formats are supported:
//!
//! * text `.out` files (tab/space separated, a header block, one line of channel
//!   names, one line of units, then numeric rows);
//! * binary `.outb` files, in all four layouts written by OpenFAST
//!   (`FileFmtID` 1–4).
//!
//! The binary layout (little-endian) is:
//!
//! ```text
//! i16  FileID                      1 WithTime, 2 WithoutTime, 3 NoCompressWithoutTime, 4 ChanLen_In
//! i16  ChanLen        (FileID 4)   length of each channel name/unit string, otherwise 10
//! i32  NumOutChans                 number of channels, excluding time
//! i32  NT                          number of time steps
//! f64  TimeScl, TimeOff (FileID 1) | f64 TimeOut1, TimeIncr (otherwise)
//! f32  ColScl[NumOutChans]  (FileID != 3)
//! f32  ColOff[NumOutChans]  (FileID != 3)
//! i32  LenDesc ; u8 DescStr[LenDesc]
//! u8   ChanName[ChanLen * (NumOutChans + 1)]   first entry is the time channel
//! u8   ChanUnit[ChanLen * (NumOutChans + 1)]
//! i32  PackedTime[NT]       (FileID 1)
//! i16  PackedData[NT * NumOutChans]   row-major (FileID 1, 2, 4)
//! f64  Data[NT * NumOutChans]         row-major (FileID 3)
//! ```
//!
//! Compressed values are unpacked as `(packed - off) / scl`.
//!
//! This module is written from the format description above; it contains no
//! code taken from OpenFAST.

use std::fmt;
use std::fs;
use std::path::Path;

/// A multi-channel time series. Channel 0 is always time.
#[derive(Debug, Clone, PartialEq)]
pub struct TimeSeries {
    /// Free-text description (binary files) or header lines (text files).
    pub description: String,
    /// Channel names, `names[0]` is the time channel (usually `"Time"`).
    pub names: Vec<String>,
    /// Channel units, same length as `names`.
    pub units: Vec<String>,
    /// Column-major data: `data[channel][step]`, same length as `names`.
    pub data: Vec<Vec<f64>>,
}

impl TimeSeries {
    /// Number of channels including time.
    pub fn n_channels(&self) -> usize {
        self.names.len()
    }

    /// Number of time steps.
    pub fn n_steps(&self) -> usize {
        self.data.first().map_or(0, Vec::len)
    }

    /// The time column.
    pub fn time(&self) -> &[f64] {
        &self.data[0]
    }

    /// Index of a channel by exact (case-insensitive) name.
    pub fn index_of(&self, name: &str) -> Option<usize> {
        self.names.iter().position(|n| n.eq_ignore_ascii_case(name))
    }

    /// Data of a channel by name.
    pub fn channel(&self, name: &str) -> Option<&[f64]> {
        self.index_of(name).map(|i| self.data[i].as_slice())
    }

    fn validate(&self) -> Result<(), OutError> {
        let n = self.names.len();
        if n == 0 || self.units.len() != n || self.data.len() != n {
            return Err(OutError::Format("names/units/data lengths differ".into()));
        }
        let nt = self.n_steps();
        if self.data.iter().any(|c| c.len() != nt) {
            return Err(OutError::Format("channels have different lengths".into()));
        }
        Ok(())
    }
}

/// Errors from reading or writing output files.
#[derive(Debug)]
pub enum OutError {
    Io(std::io::Error),
    Format(String),
}

impl fmt::Display for OutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OutError::Io(e) => write!(f, "I/O error: {e}"),
            OutError::Format(m) => write!(f, "format error: {m}"),
        }
    }
}

impl std::error::Error for OutError {}

impl From<std::io::Error> for OutError {
    fn from(e: std::io::Error) -> Self {
        OutError::Io(e)
    }
}

/// Binary layouts written by OpenFAST.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryFormat {
    /// FileID 1: int16-compressed channels, int32-compressed time column.
    WithTime,
    /// FileID 2: int16-compressed channels, uniform time (start + increment).
    WithoutTime,
    /// FileID 3: uncompressed float64 channels, uniform time.
    NoCompressWithoutTime,
    /// FileID 4: like 2 but with a configurable channel-name length.
    ChanLenIn(u16),
}

impl BinaryFormat {
    fn id(self) -> i16 {
        match self {
            BinaryFormat::WithTime => 1,
            BinaryFormat::WithoutTime => 2,
            BinaryFormat::NoCompressWithoutTime => 3,
            BinaryFormat::ChanLenIn(_) => 4,
        }
    }
}

struct Cursor<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], OutError> {
        let end = self
            .pos
            .checked_add(n)
            .filter(|&e| e <= self.buf.len())
            .ok_or_else(|| {
                OutError::Format(format!(
                    "unexpected end of file at byte {} (need {n} more)",
                    self.pos
                ))
            })?;
        let s = &self.buf[self.pos..end];
        self.pos = end;
        Ok(s)
    }
    fn i16(&mut self) -> Result<i16, OutError> {
        Ok(i16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn i32(&mut self) -> Result<i32, OutError> {
        Ok(i32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn f32(&mut self) -> Result<f32, OutError> {
        Ok(f32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn f64(&mut self) -> Result<f64, OutError> {
        Ok(f64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn strings(&mut self, count: usize, len: usize) -> Result<Vec<String>, OutError> {
        let raw = self.take(count * len)?;
        Ok(raw
            .chunks(len)
            .map(|c| String::from_utf8_lossy(c).trim().to_string())
            .collect())
    }
}

fn count(v: i32, what: &str) -> Result<usize, OutError> {
    usize::try_from(v).map_err(|_| OutError::Format(format!("negative {what}: {v}")))
}

/// Parse an OpenFAST binary output from bytes.
pub fn parse_outb(buf: &[u8]) -> Result<TimeSeries, OutError> {
    let mut c = Cursor { buf, pos: 0 };
    let file_id = c.i16()?;
    if !(1..=4).contains(&file_id) {
        return Err(OutError::Format(format!("unknown FileID {file_id}")));
    }
    let chan_len = if file_id == 4 {
        count(i32::from(c.i16()?), "ChanLen")?
    } else {
        10
    };
    if chan_len == 0 {
        return Err(OutError::Format("ChanLen is zero".into()));
    }
    let nc = count(c.i32()?, "NumOutChans")?;
    let nt = count(c.i32()?, "NT")?;
    let (t_a, t_b) = (c.f64()?, c.f64()?);
    let (scl, off) = if file_id == 3 {
        (vec![1.0f32; nc], vec![0.0f32; nc])
    } else {
        let s = (0..nc).map(|_| c.f32()).collect::<Result<Vec<_>, _>>()?;
        let o = (0..nc).map(|_| c.f32()).collect::<Result<Vec<_>, _>>()?;
        (s, o)
    };
    let len_desc = count(c.i32()?, "LenDesc")?;
    let description = String::from_utf8_lossy(c.take(len_desc)?)
        .trim()
        .to_string();
    let names = c.strings(nc + 1, chan_len)?;
    let units = c.strings(nc + 1, chan_len)?;

    let time: Vec<f64> = if file_id == 1 {
        let (scl_t, off_t) = (t_a, t_b);
        if scl_t == 0.0 {
            return Err(OutError::Format("TimeScl is zero".into()));
        }
        (0..nt)
            .map(|_| c.i32().map(|p| (f64::from(p) - off_t) / scl_t))
            .collect::<Result<_, _>>()?
    } else {
        (0..nt).map(|i| t_a + t_b * i as f64).collect()
    };

    let mut data = vec![Vec::with_capacity(nt); nc + 1];
    data[0] = time;
    for _ in 0..nt {
        for j in 0..nc {
            let v = if file_id == 3 {
                c.f64()?
            } else {
                let s = f64::from(scl[j]);
                let p = f64::from(c.i16()?);
                if s == 0.0 {
                    return Err(OutError::Format(format!("ColScl[{j}] is zero")));
                }
                (p - f64::from(off[j])) / s
            };
            data[j + 1].push(v);
        }
    }
    if c.pos != buf.len() {
        return Err(OutError::Format(format!(
            "{} trailing bytes after data",
            buf.len() - c.pos
        )));
    }
    let ts = TimeSeries {
        description,
        names,
        units,
        data,
    };
    ts.validate()?;
    Ok(ts)
}

/// Read an OpenFAST binary output file (`.outb`).
pub fn read_outb(path: impl AsRef<Path>) -> Result<TimeSeries, OutError> {
    parse_outb(&fs::read(path)?)
}

/// Parse an OpenFAST text output (`.out`).
///
/// The channel-name line is located as the first line whose first token is
/// `Time` (case-insensitive) and which is followed by a units line and at least
/// one numeric row. All lines before it form the description.
pub fn parse_out_text(text: &str) -> Result<TimeSeries, OutError> {
    let lines: Vec<&str> = text.lines().collect();
    let header_idx = lines
        .iter()
        .position(|l| {
            l.split_whitespace()
                .next()
                .is_some_and(|t| t.eq_ignore_ascii_case("time"))
        })
        .ok_or_else(|| OutError::Format("no channel-name line starting with Time".into()))?;
    let names: Vec<String> = lines[header_idx]
        .split_whitespace()
        .map(str::to_string)
        .collect();
    let units: Vec<String> = lines
        .get(header_idx + 1)
        .ok_or_else(|| OutError::Format("missing units line".into()))?
        .split_whitespace()
        .map(str::to_string)
        .collect();
    if units.len() != names.len() {
        return Err(OutError::Format(format!(
            "{} channel names but {} units",
            names.len(),
            units.len()
        )));
    }
    let mut data = vec![Vec::new(); names.len()];
    for (k, line) in lines.iter().enumerate().skip(header_idx + 2) {
        if line.trim().is_empty() {
            continue;
        }
        let vals: Vec<&str> = line.split_whitespace().collect();
        if vals.len() != names.len() {
            return Err(OutError::Format(format!(
                "line {}: expected {} values, found {}",
                k + 1,
                names.len(),
                vals.len()
            )));
        }
        for (j, v) in vals.iter().enumerate() {
            let x: f64 = v.parse().map_err(|_| {
                OutError::Format(format!("line {}: cannot parse {v:?} as a number", k + 1))
            })?;
            data[j].push(x);
        }
    }
    let description = lines[..header_idx]
        .iter()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    let ts = TimeSeries {
        description,
        names,
        units,
        data,
    };
    ts.validate()?;
    Ok(ts)
}

/// Read an OpenFAST text output file (`.out`).
pub fn read_out_text(path: impl AsRef<Path>) -> Result<TimeSeries, OutError> {
    parse_out_text(&fs::read_to_string(path)?)
}

/// Write a text output in OpenFAST-like layout (tab separated).
pub fn format_out_text(ts: &TimeSeries) -> Result<String, OutError> {
    ts.validate()?;
    let mut s = String::new();
    for l in ts.description.lines() {
        s.push_str(l);
        s.push('\n');
    }
    s.push('\n');
    s.push_str(&ts.names.join("\t"));
    s.push('\n');
    s.push_str(&ts.units.join("\t"));
    s.push('\n');
    for i in 0..ts.n_steps() {
        let row: Vec<String> = ts.data.iter().map(|c| format!("{:.10E}", c[i])).collect();
        s.push_str(&row.join("\t"));
        s.push('\n');
    }
    Ok(s)
}

/// Compute (scale, offset) mapping `[min, max]` onto `[lo, hi]` so that
/// `packed = value * scale + offset`.
fn pack_range(min: f64, max: f64, lo: f64, hi: f64) -> (f64, f64) {
    if max > min {
        let scl = (hi - lo) / (max - min);
        (scl, lo - min * scl)
    } else {
        (1.0, lo - min)
    }
}

fn pad(s: &str, len: usize) -> Vec<u8> {
    let mut b: Vec<u8> = s.bytes().take(len).collect();
    b.resize(len, b' ');
    b
}

/// Serialize a time series to the OpenFAST binary layout.
///
/// For layouts without an explicit time column the time channel must be
/// uniformly spaced (checked to 1e-9 relative).
pub fn format_outb(ts: &TimeSeries, fmt: BinaryFormat) -> Result<Vec<u8>, OutError> {
    ts.validate()?;
    let nc = ts.n_channels() - 1;
    let nt = ts.n_steps();
    let time = ts.time();
    let mut b = Vec::new();
    b.extend_from_slice(&fmt.id().to_le_bytes());
    let chan_len = match fmt {
        BinaryFormat::ChanLenIn(n) => {
            let n = i16::try_from(n)
                .ok()
                .filter(|&n| n > 0)
                .ok_or_else(|| OutError::Format(format!("invalid ChanLen {n}")))?;
            b.extend_from_slice(&n.to_le_bytes());
            n as usize
        }
        _ => 10,
    };
    let to_i32 = |v: usize, w: &str| {
        i32::try_from(v).map_err(|_| OutError::Format(format!("{w} too large")))
    };
    b.extend_from_slice(&to_i32(nc, "NumOutChans")?.to_le_bytes());
    b.extend_from_slice(&to_i32(nt, "NT")?.to_le_bytes());

    let mut packed_time = Vec::new();
    if fmt == BinaryFormat::WithTime {
        let (min, max) = minmax(time);
        let (scl, off) = pack_range(min, max, f64::from(i32::MIN + 1), f64::from(i32::MAX - 1));
        b.extend_from_slice(&scl.to_le_bytes());
        b.extend_from_slice(&off.to_le_bytes());
        packed_time = time
            .iter()
            .map(|t| (t * scl + off).round() as i32)
            .collect();
    } else {
        let t0 = time.first().copied().unwrap_or(0.0);
        let dt = if nt > 1 { time[1] - time[0] } else { 0.0 };
        for (i, t) in time.iter().enumerate() {
            let expect = t0 + dt * i as f64;
            if (t - expect).abs() > 1e-9 * (1.0 + expect.abs()) {
                return Err(OutError::Format(format!(
                    "time is not uniform at step {i}; use BinaryFormat::WithTime"
                )));
            }
        }
        b.extend_from_slice(&t0.to_le_bytes());
        b.extend_from_slice(&dt.to_le_bytes());
    }

    let mut scales = Vec::with_capacity(nc);
    if fmt != BinaryFormat::NoCompressWithoutTime {
        let ranges: Vec<(f32, f32)> = ts.data[1..]
            .iter()
            .map(|c| {
                let (min, max) = minmax(c);
                let (s, o) = pack_range(min, max, -32767.0, 32767.0);
                (s as f32, o as f32)
            })
            .collect();
        for (s, _) in &ranges {
            b.extend_from_slice(&s.to_le_bytes());
        }
        for (_, o) in &ranges {
            b.extend_from_slice(&o.to_le_bytes());
        }
        scales = ranges;
    }
    b.extend_from_slice(&to_i32(ts.description.len(), "LenDesc")?.to_le_bytes());
    b.extend_from_slice(ts.description.as_bytes());
    for n in &ts.names {
        b.extend(pad(n, chan_len));
    }
    for u in &ts.units {
        b.extend(pad(u, chan_len));
    }
    for p in packed_time {
        b.extend_from_slice(&p.to_le_bytes());
    }
    for i in 0..nt {
        for (j, col) in ts.data[1..].iter().enumerate() {
            let v = col[i];
            if fmt == BinaryFormat::NoCompressWithoutTime {
                b.extend_from_slice(&v.to_le_bytes());
            } else {
                let (s, o) = scales[j];
                let p = (v * f64::from(s) + f64::from(o))
                    .round()
                    .clamp(-32768.0, 32767.0) as i16;
                b.extend_from_slice(&p.to_le_bytes());
            }
        }
    }
    Ok(b)
}

fn minmax(v: &[f64]) -> (f64, f64) {
    v.iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &x| {
            (a.min(x), b.max(x))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(nt: usize) -> TimeSeries {
        let t: Vec<f64> = (0..nt).map(|i| 0.05 * i as f64).collect();
        let a: Vec<f64> = t.iter().map(|x| (2.0 * x).sin() * 1.0e4).collect();
        let b: Vec<f64> = t.iter().map(|x| 11.4 + 0.3 * x).collect();
        let c = vec![3.5; nt];
        TimeSeries {
            description: "WTSim unit test".into(),
            names: vec![
                "Time".into(),
                "RootMyb1".into(),
                "RotSpeed".into(),
                "Const".into(),
            ],
            units: vec!["(s)".into(), "(kN-m)".into(), "(rpm)".into(), "(-)".into()],
            data: vec![t, a, b, c],
        }
    }

    fn max_abs_err(x: &TimeSeries, y: &TimeSeries) -> f64 {
        x.data
            .iter()
            .flatten()
            .zip(y.data.iter().flatten())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f64::max)
    }

    #[test]
    fn uncompressed_roundtrip_is_exact() {
        let ts = sample(101);
        let bytes = format_outb(&ts, BinaryFormat::NoCompressWithoutTime).unwrap();
        let back = parse_outb(&bytes).unwrap();
        assert_eq!(back.names, ts.names);
        assert_eq!(back.units, ts.units);
        assert_eq!(back.description, ts.description);
        assert_eq!(back.data[1..], ts.data[1..]);
        assert!(max_abs_err(&back, &ts) < 1e-12);
    }

    #[test]
    fn compressed_roundtrip_within_quantization() {
        let ts = sample(201);
        for fmt in [
            BinaryFormat::WithTime,
            BinaryFormat::WithoutTime,
            BinaryFormat::ChanLenIn(20),
        ] {
            let back = parse_outb(&format_outb(&ts, fmt).unwrap()).unwrap();
            assert_eq!(back.names, ts.names, "{fmt:?}");
            for j in 1..ts.n_channels() {
                let (min, max) = minmax(&ts.data[j]);
                // int16 quantization: half a step of the 65534-count range (+ f32 rounding)
                let tol = (max - min) / 65534.0 * 0.5 + 1e-6 * (1.0 + max.abs());
                for (a, b) in ts.data[j].iter().zip(&back.data[j]) {
                    assert!((a - b).abs() <= tol, "{fmt:?} ch {j}: {a} vs {b}");
                }
            }
            for (a, b) in ts.time().iter().zip(back.time()) {
                assert!((a - b).abs() < 1e-6, "{fmt:?} time {a} vs {b}");
            }
        }
    }

    #[test]
    fn long_channel_names_need_chanlen_format() {
        let mut ts = sample(5);
        ts.names[1] = "VeryLongChannelName".into();
        let short = parse_outb(&format_outb(&ts, BinaryFormat::WithoutTime).unwrap()).unwrap();
        assert_eq!(short.names[1], "VeryLongCh");
        let long = parse_outb(&format_outb(&ts, BinaryFormat::ChanLenIn(20)).unwrap()).unwrap();
        assert_eq!(long.names[1], "VeryLongChannelName");
    }

    #[test]
    fn text_roundtrip() {
        let ts = sample(50);
        let txt = format_out_text(&ts).unwrap();
        let back = parse_out_text(&txt).unwrap();
        assert_eq!(back.names, ts.names);
        assert_eq!(back.units, ts.units);
        assert!(max_abs_err(&back, &ts) < 1e-6);
        assert_eq!(back.channel("rotspeed").unwrap().len(), 50);
    }

    #[test]
    fn truncated_and_trailing_bytes_are_errors() {
        let bytes = format_outb(&sample(10), BinaryFormat::NoCompressWithoutTime).unwrap();
        assert!(parse_outb(&bytes[..bytes.len() - 1]).is_err());
        let mut extra = bytes.clone();
        extra.push(0);
        assert!(parse_outb(&extra).is_err());
        let mut bad = bytes;
        bad[0] = 9;
        assert!(parse_outb(&bad).is_err());
    }

    #[test]
    fn non_uniform_time_requires_with_time() {
        let mut ts = sample(10);
        ts.data[0][5] += 0.01;
        assert!(format_outb(&ts, BinaryFormat::WithoutTime).is_err());
        assert!(format_outb(&ts, BinaryFormat::WithTime).is_ok());
    }

    #[test]
    fn text_with_header_block() {
        let txt = "Predictions were generated on 13-Dec-2026\nTest description\n\n\
                   Time\tGenPwr\n(s)\t(kW)\n0.0\t1.5\n0.1\t2.5E+00\n";
        let ts = parse_out_text(txt).unwrap();
        assert_eq!(ts.n_steps(), 2);
        assert_eq!(ts.channel("GenPwr").unwrap(), &[1.5, 2.5]);
        assert!(ts.description.contains("Test description"));
    }
}
