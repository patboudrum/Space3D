//! 3D colour lookup tables: the Adobe / Resolve `.cube` text format.
//!
//! A table maps an input colour to an output colour through a cube of `size³` samples. In the
//! file the red index runs fastest, then green, then blue, which is exactly the order of a 3D
//! texture's texels (x = red, y = green, z = blue).

use std::path::Path;

/// The smallest table (two samples per channel: an identity or a plain tint).
pub const MIN_LUT_SIZE: u32 = 2;
/// The largest table accepted (129³ samples ≈ 17 MB on the GPU, a 40 MB text file).
pub const MAX_LUT_SIZE: u32 = 129;
/// The largest file read, in bytes: a guard against reading something that is not a LUT.
pub const MAX_LUT_FILE_BYTES: u64 = 96 * 1024 * 1024;

/// Why a LUT file could not be used.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum LutError {
    /// The file could not be read (missing, no permission, not text).
    #[error("cannot read the file: {0}")]
    Read(String),
    /// The file is bigger than any LUT should be.
    #[error("the file is too big for a LUT ({0} bytes)")]
    TooBig(u64),
    /// A line could not be understood.
    #[error("line {line}: {reason}")]
    Line {
        /// 1-based line number.
        line: usize,
        /// What is wrong with it.
        reason: String,
    },
    /// The file holds a 1D table (only 3D tables are supported).
    #[error("1D tables are not supported (use a 3D .cube file)")]
    OneDimensional,
    /// The file never says how big the table is.
    #[error("the file has no LUT_3D_SIZE line")]
    NoSize,
    /// The size is outside [`MIN_LUT_SIZE`]`..=`[`MAX_LUT_SIZE`].
    #[error("LUT_3D_SIZE {0} is outside {MIN_LUT_SIZE}..={MAX_LUT_SIZE}")]
    BadSize(u32),
    /// The number of samples does not match the size.
    #[error("expected {expected} colours, found {found}")]
    Count {
        /// `size³`.
        expected: usize,
        /// What the file holds.
        found: usize,
    },
    /// The domain is empty or reversed.
    #[error("the input domain is empty")]
    BadDomain,
}

/// A 3D table, ready to upload.
#[derive(Debug, Clone, PartialEq)]
pub struct Lut3d {
    /// Samples per channel.
    pub size: u32,
    /// The input value that maps to the first sample, per channel (0 by default).
    pub domain_min: [f32; 3],
    /// The input value that maps to the last sample, per channel (1 by default).
    pub domain_max: [f32; 3],
    /// `size³` RGB triples, red index fastest.
    pub data: Vec<[f32; 3]>,
}

impl Lut3d {
    /// A table that changes nothing (the colour of each sample is its own position).
    pub fn identity(size: u32) -> Self {
        let step = 1.0 / (size - 1) as f32;
        let n = size as usize;
        let data = (0..n * n * n)
            .map(|i| {
                let [r, g, b] = [i % n, (i / n) % n, i / (n * n)];
                [r, g, b].map(|v| v as f32 * step)
            })
            .collect();
        Self {
            size,
            domain_min: [0.0; 3],
            domain_max: [1.0; 3],
            data,
        }
    }

    /// Reads a `.cube` file.
    pub fn read(path: &Path) -> Result<Self, LutError> {
        let meta = std::fs::metadata(path).map_err(|e| LutError::Read(e.to_string()))?;
        if meta.len() > MAX_LUT_FILE_BYTES {
            return Err(LutError::TooBig(meta.len()));
        }
        let text = std::fs::read_to_string(path).map_err(|e| LutError::Read(e.to_string()))?;
        Self::parse(&text)
    }

    /// Parses the text of a `.cube` file.
    pub fn parse(text: &str) -> Result<Self, LutError> {
        let mut size: Option<u32> = None;
        let mut domain = ([0.0; 3], [1.0; 3]);
        let mut data: Vec<[f32; 3]> = Vec::new();
        for (index, raw) in text.lines().enumerate() {
            let line = index + 1;
            let content = raw.trim();
            if content.is_empty() || content.starts_with('#') {
                continue;
            }
            let bad = |reason: &str| LutError::Line {
                line,
                reason: reason.to_owned(),
            };
            let mut words = content.split_whitespace();
            let first = words.next().expect("a non-empty line has a word");
            match first {
                "TITLE" => {}
                "LUT_1D_SIZE" | "LUT_1D_INPUT_RANGE" => return Err(LutError::OneDimensional),
                "LUT_3D_SIZE" => {
                    let n: u32 = words
                        .next()
                        .and_then(|w| w.parse().ok())
                        .ok_or_else(|| bad("LUT_3D_SIZE needs a whole number"))?;
                    if !(MIN_LUT_SIZE..=MAX_LUT_SIZE).contains(&n) {
                        return Err(LutError::BadSize(n));
                    }
                    size = Some(n);
                    data.reserve(n as usize * n as usize * n as usize);
                }
                "DOMAIN_MIN" => domain.0 = floats::<3>(words).map_err(|r| bad(&r))?,
                "DOMAIN_MAX" => domain.1 = floats::<3>(words).map_err(|r| bad(&r))?,
                "LUT_3D_INPUT_RANGE" => {
                    let both = floats::<2>(words).map_err(|r| bad(&r))?;
                    domain = ([both[0]; 3], [both[1]; 3]);
                }
                word if word.starts_with(|c: char| c.is_ascii_alphabetic()) => {
                    return Err(bad(&format!("unknown keyword {word}")));
                }
                _ => {
                    if size.is_none() {
                        return Err(bad("colours before LUT_3D_SIZE"));
                    }
                    let rgb = floats::<3>(content.split_whitespace()).map_err(|r| bad(&r))?;
                    data.push(rgb);
                }
            }
        }
        let size = size.ok_or(LutError::NoSize)?;
        let expected = (size as usize).pow(3);
        if data.len() != expected {
            return Err(LutError::Count {
                expected,
                found: data.len(),
            });
        }
        if (0..3).any(|c| domain.1[c] <= domain.0[c]) {
            return Err(LutError::BadDomain);
        }
        Ok(Self {
            size,
            domain_min: domain.0,
            domain_max: domain.1,
            data,
        })
    }
}

/// `N` finite numbers, one per word, and nothing else.
fn floats<'a, const N: usize>(
    mut words: impl Iterator<Item = &'a str>,
) -> Result<[f32; N], String> {
    let mut out = [0.0; N];
    for slot in &mut out {
        let word = words
            .next()
            .ok_or_else(|| format!("expected {N} numbers"))?;
        let value: f32 = word
            .parse()
            .map_err(|_| format!("\"{word}\" is not a number"))?;
        if !value.is_finite() {
            return Err(format!("\"{word}\" is not finite"));
        }
        *slot = value;
    }
    if words.next().is_some() {
        return Err(format!("expected {N} numbers"));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cube(size: u32, header: &str) -> String {
        let n = size as usize;
        let mut text = format!("TITLE \"t\"\n# comment\n{header}LUT_3D_SIZE {size}\n");
        for i in 0..n * n * n {
            let [r, g, b] = [i % n, (i / n) % n, i / (n * n)];
            let f = |v: usize| v as f32 / (n - 1) as f32;
            text += &format!("{} {} {}\n", f(r), f(g), f(b));
        }
        text
    }

    #[test]
    fn an_identity_file_parses_to_the_identity_table() {
        let lut = Lut3d::parse(&cube(3, "")).unwrap();
        assert_eq!(lut, Lut3d::identity(3));
        assert_eq!(lut.data[1], [0.5, 0.0, 0.0], "red runs fastest");
        assert_eq!(lut.data[3], [0.0, 0.5, 0.0], "then green");
        assert_eq!(lut.data[9], [0.0, 0.0, 0.5], "then blue");
    }

    #[test]
    fn the_domain_and_blank_lines_and_windows_line_ends_are_understood() {
        let text = cube(2, "DOMAIN_MIN -0.5 0 0\nDOMAIN_MAX 4 1 1\n\n").replace('\n', "\r\n");
        let lut = Lut3d::parse(&text).unwrap();
        assert_eq!(lut.domain_min, [-0.5, 0.0, 0.0]);
        assert_eq!(lut.domain_max, [4.0, 1.0, 1.0]);
        let ranged = Lut3d::parse(&cube(2, "LUT_3D_INPUT_RANGE 0 2\n")).unwrap();
        assert_eq!(ranged.domain_max, [2.0; 3]);
    }

    #[test]
    fn broken_files_are_refused_with_a_reason() {
        let ok = cube(2, "");
        assert_eq!(
            Lut3d::parse("LUT_1D_SIZE 4\n"),
            Err(LutError::OneDimensional)
        );
        assert_eq!(Lut3d::parse("# nothing\n"), Err(LutError::NoSize));
        assert_eq!(Lut3d::parse("LUT_3D_SIZE 1\n"), Err(LutError::BadSize(1)));
        assert_eq!(
            Lut3d::parse("LUT_3D_SIZE 500\n"),
            Err(LutError::BadSize(500))
        );
        let short = ok
            .lines()
            .take(ok.lines().count() - 1)
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(
            Lut3d::parse(&short),
            Err(LutError::Count {
                expected: 8,
                found: 7
            })
        );
        let extra = format!("{ok}0 0 0\n");
        assert!(matches!(
            Lut3d::parse(&extra),
            Err(LutError::Count { found: 9, .. })
        ));
        assert!(matches!(
            Lut3d::parse("0 0 0\nLUT_3D_SIZE 2\n"),
            Err(LutError::Line { line: 1, .. })
        ));
        assert!(matches!(
            Lut3d::parse(&ok.replacen("1 1 1", "1 x 1", 1)),
            Err(LutError::Line { line: 11, .. })
        ));
        let nan = ok.replacen("1 1 1", "1 nan 1", 1);
        assert!(matches!(
            Lut3d::parse(&nan),
            Err(LutError::Line { line: 11, .. })
        ));
        let two = ok.replacen("1 1 1", "1 1", 1);
        assert!(matches!(Lut3d::parse(&two), Err(LutError::Line { .. })));
        let domain = cube(2, "DOMAIN_MIN 1 1 1\nDOMAIN_MAX 0 0 0\n");
        assert_eq!(Lut3d::parse(&domain), Err(LutError::BadDomain));
        assert!(matches!(
            Lut3d::parse("WHAT 3\n"),
            Err(LutError::Line { line: 1, .. })
        ));
    }

    #[test]
    fn a_missing_file_is_a_read_error() {
        let err = Lut3d::read(Path::new("/nonexistent/none.cube")).unwrap_err();
        assert!(matches!(err, LutError::Read(_)));
    }
}
