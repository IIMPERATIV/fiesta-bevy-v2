//! Reader for Gamebryo KFM 2.0.0.0b animation manifests (Fiesta Online).
//!
//! Layout follows niftools `kfm.xml` for version `0x0200000b`:
//! header line, unknown byte, NIF file name, master bone, four unknown
//! scalars, `num_animations`, then one `Animation` per entry and a final
//! unknown int.
//!
//! Fiesta extension: `Num TextKeyPairs` inside a `Transition` is followed by
//! that many 8-byte pairs (`i32` event code, `f32` time). `kfm.xml` documents
//! only the count. Without consuming those bytes the reader drifts and hits a
//! bogus string length. Verified on `Fighter-m.kfm`: 212 animations, 44730
//! transitions, 83 text key pairs, final int 0, EOF reached exactly at 436443.

use std::fmt;

const HEADER_PREFIX: &str = ";Gamebryo KFM File Version ";
const VERSION_2000B: &str = "2.0.0.0b";
const VERSION_124B: &str = "1.2.4b";
const MAX_ITEMS: usize = 1_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KfmVersion {
    /// Fiesta's main format: unknown byte, no per-animation name.
    V2000b,
    /// Older assets: no unknown byte, an extra `Name` per animation.
    V124b,
}

#[derive(Debug, Clone)]
pub struct Kfm {
    pub version: String,
    pub version_kind: KfmVersion,
    pub nif_file_name: String,
    pub master: String,
    pub unknown_byte: u8,
    pub unknown_int_1: i32,
    pub unknown_int_2: i32,
    pub unknown_float_1: f32,
    pub unknown_float_2: f32,
    pub animations: Vec<Animation>,
    pub unknown_int_3: i32,
}

#[derive(Debug, Clone)]
pub struct Animation {
    /// Fiesta event code, e.g. 101010 for `NorStd_One`, 201020 for `Walk_Two`.
    pub event_code: i32,
    /// Only present in the older 1.2.4b manifests (`NormalStand`, ...).
    pub name: Option<String>,
    pub kf_file_name: String,
    pub index: i32,
    pub transitions: Vec<Transition>,
}

#[derive(Debug, Clone)]
pub struct Transition {
    /// Event code of the animation this transition refers to.
    pub animation: i32,
    pub kind: i32,
    /// Only present when `kind != 5`.
    pub duration: Option<f32>,
    pub intermediate_anims: Vec<IntermediateAnim>,
    pub text_keys: Vec<TextKeyPair>,
}

#[derive(Debug, Clone)]
pub struct IntermediateAnim {
    /// Fiesta stores two events per intermediate animation, e.g. `end` and
    /// `start`. `kfm.xml` documents an int plus one sized string; that layout
    /// does not match the shipped 2.0.0.0b files.
    pub end_event: String,
    pub start_event: String,
}

#[derive(Debug, Clone, Copy)]
pub struct TextKeyPair {
    pub event_code: i32,
    pub time: f32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KfmError {
    BadHeader,
    UnsupportedVersion(String),
    Eof { at: usize, wanted: usize, len: usize },
    BadStringLength(i32),
    TooManyItems(usize),
    TrailingBytes(usize),
}

impl fmt::Display for KfmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadHeader => write!(f, "not a Gamebryo KFM file"),
            Self::UnsupportedVersion(v) => write!(f, "unsupported KFM version {v}"),
            Self::Eof { at, wanted, len } => {
                write!(f, "unexpected end of KFM: wanted {wanted} bytes at {at}, file is {len}")
            }
            Self::BadStringLength(n) => write!(f, "implausible KFM string length {n}"),
            Self::TooManyItems(n) => write!(f, "implausible KFM item count {n}"),
            Self::TrailingBytes(n) => write!(f, "{n} trailing bytes after KFM data"),
        }
    }
}

impl std::error::Error for KfmError {}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], KfmError> {
        let end = self.pos.checked_add(n).ok_or(KfmError::Eof {
            at: self.pos,
            wanted: n,
            len: self.data.len(),
        })?;
        if end > self.data.len() {
            return Err(KfmError::Eof {
                at: self.pos,
                wanted: n,
                len: self.data.len(),
            });
        }
        let slice = &self.data[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    fn u8(&mut self) -> Result<u8, KfmError> {
        Ok(self.take(1)?[0])
    }

    fn i32(&mut self) -> Result<i32, KfmError> {
        Ok(i32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    fn f32(&mut self) -> Result<f32, KfmError> {
        Ok(f32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    fn sized_string(&mut self) -> Result<String, KfmError> {
        let n = self.i32()?;
        if n < 0 || n as usize > MAX_ITEMS {
            return Err(KfmError::BadStringLength(n));
        }
        let bytes = self.take(n as usize)?;
        Ok(String::from_utf8_lossy(bytes).into_owned())
    }

    fn count(&mut self) -> Result<usize, KfmError> {
        let n = self.i32()?;
        if n < 0 || n as usize > MAX_ITEMS {
            return Err(KfmError::TooManyItems(n as usize));
        }
        Ok(n as usize)
    }
}

/// Parse a Fiesta `.kfm` animation manifest.
pub fn parse_kfm(data: &[u8]) -> Result<Kfm, KfmError> {
    let mut reader = Reader::new(data);
    let eol = data
        .iter()
        .position(|&b| b == b'\n')
        .ok_or(KfmError::BadHeader)?;
    let header = String::from_utf8_lossy(&data[..eol]).trim_end_matches('\r').to_string();
    reader.take(eol + 1)?;

    let version = header
        .strip_prefix(HEADER_PREFIX)
        .ok_or(KfmError::BadHeader)?
        .to_string();
    let version_kind = match version.as_str() {
        VERSION_2000B => KfmVersion::V2000b,
        VERSION_124B => KfmVersion::V124b,
        _ => return Err(KfmError::UnsupportedVersion(version)),
    };
    // kfm.xml: `Unknown Byte` has ver1=2.0, so 1.2.4b starts straight with
    // the NIF file name.
    let unknown_byte = if version_kind == KfmVersion::V124b {
        0
    } else {
        reader.u8()?
    };
    let nif_file_name = reader.sized_string()?;
    let master = reader.sized_string()?;
    let unknown_int_1 = reader.i32()?;
    let unknown_int_2 = reader.i32()?;
    let unknown_float_1 = reader.f32()?;
    let unknown_float_2 = reader.f32()?;
    let num_animations = reader.count()?;

    let mut animations = Vec::with_capacity(num_animations);
    for _ in 0..num_animations {
        let event_code = reader.i32()?;
        // `Name` in kfm.xml has ver2=1.2.4b, so 2.0.0.0b has only the KF name.
        let name = if version_kind == KfmVersion::V124b {
            Some(reader.sized_string()?)
        } else {
            None
        };
        let kf_file_name = reader.sized_string()?;
        let index = reader.i32()?;
        let num_transitions = reader.count()?;
        let mut transitions = Vec::with_capacity(num_transitions);
        for _ in 0..num_transitions {
            let animation = reader.i32()?;
            let kind = reader.i32()?;
            let mut duration = None;
            let mut intermediate_anims = Vec::new();
            let mut text_keys = Vec::new();
            if kind != 5 {
                duration = Some(reader.f32()?);
                let num_intermediate = reader.count()?;
                for _ in 0..num_intermediate {
                    intermediate_anims.push(IntermediateAnim {
                        end_event: reader.sized_string()?,
                        start_event: reader.sized_string()?,
                    });
                }
                let num_text_keys = reader.count()?;
                for _ in 0..num_text_keys {
                    text_keys.push(TextKeyPair {
                        event_code: reader.i32()?,
                        time: reader.f32()?,
                    });
                }
            }
            transitions.push(Transition {
                animation,
                kind,
                duration,
                intermediate_anims,
                text_keys,
            });
        }
        animations.push(Animation {
            event_code,
            name,
            kf_file_name,
            index,
            transitions,
        });
    }

    let unknown_int_3 = reader.i32()?;
    if reader.pos != data.len() {
        return Err(KfmError::TrailingBytes(data.len() - reader.pos));
    }

    Ok(Kfm {
        version,
        version_kind,
        nif_file_name,
        master,
        unknown_byte,
        unknown_int_1,
        unknown_int_2,
        unknown_float_1,
        unknown_float_2,
        animations,
        unknown_int_3,
    })
}

impl Kfm {
    /// Animation with the given Fiesta event code, if present.
    pub fn by_event_code(&self, code: i32) -> Option<&Animation> {
        self.animations.iter().find(|anim| anim.event_code == code)
    }

    /// Animation whose KF file name matches (case-insensitive).
    pub fn by_name(&self, name: &str) -> Option<&Animation> {
        self.animations
            .iter()
            .find(|anim| anim.kf_file_name.eq_ignore_ascii_case(name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn minimal() -> Vec<u8> {
        let mut b = Vec::new();
        b.extend_from_slice(b";Gamebryo KFM File Version 2.0.0.0b\n");
        b.push(1);
        for s in ["set200.nif", "Bip01"] {
            b.extend_from_slice(&(s.len() as i32).to_le_bytes());
            b.extend_from_slice(s.as_bytes());
        }
        b.extend_from_slice(&1i32.to_le_bytes());
        b.extend_from_slice(&0i32.to_le_bytes());
        b.extend_from_slice(&0.25f32.to_le_bytes());
        b.extend_from_slice(&0.1f32.to_le_bytes());
        b.extend_from_slice(&1i32.to_le_bytes()); // one animation
        b.extend_from_slice(&101010i32.to_le_bytes());
        let kf = "NorStd_One.kf";
        b.extend_from_slice(&(kf.len() as i32).to_le_bytes());
        b.extend_from_slice(kf.as_bytes());
        b.extend_from_slice(&0i32.to_le_bytes()); // index
        b.extend_from_slice(&1i32.to_le_bytes()); // one transition
        b.extend_from_slice(&101010i32.to_le_bytes());
        b.extend_from_slice(&5i32.to_le_bytes()); // type 5: no extra fields
        b.extend_from_slice(&0i32.to_le_bytes()); // unknown int 3
        b
    }

    #[test]
    fn parses_minimal_manifest() {
        let kfm = parse_kfm(&minimal()).unwrap();
        assert_eq!(kfm.version, "2.0.0.0b");
        assert_eq!(kfm.version_kind, KfmVersion::V2000b);
        assert_eq!(kfm.nif_file_name, "set200.nif");
        assert_eq!(kfm.master, "Bip01");
        assert_eq!(kfm.animations.len(), 1);
        assert_eq!(kfm.animations[0].event_code, 101010);
        assert_eq!(kfm.animations[0].name, None);
        assert_eq!(kfm.animations[0].kf_file_name, "NorStd_One.kf");
        assert_eq!(kfm.animations[0].transitions.len(), 1);
        assert_eq!(kfm.animations[0].transitions[0].kind, 5);
        assert_eq!(kfm.unknown_int_3, 0);
        assert!(kfm.by_event_code(101010).is_some());
        assert!(kfm.by_event_code(999999).is_none());
    }

    #[test]
    fn consumes_text_key_pairs() {
        let mut b = minimal();
        // Replace the type-5 transition with type 3 + one text key pair.
        let marker = 101010i32.to_le_bytes().to_vec();
        let last = b.len() - 12; // transition ref + type + unknown int 3
        b.truncate(last);
        b.extend_from_slice(&marker);
        b.extend_from_slice(&3i32.to_le_bytes());
        b.extend_from_slice(&0.2f32.to_le_bytes());
        b.extend_from_slice(&0i32.to_le_bytes()); // intermediate anims
        b.extend_from_slice(&1i32.to_le_bytes()); // one text key pair
        b.extend_from_slice(&806007i32.to_le_bytes());
        b.extend_from_slice(&(-1.0f32).to_le_bytes());
        b.extend_from_slice(&0i32.to_le_bytes()); // unknown int 3
        let kfm = parse_kfm(&b).unwrap();
        assert_eq!(kfm.animations[0].transitions[0].duration, Some(0.2));
        assert_eq!(kfm.animations[0].transitions[0].text_keys.len(), 1);
        assert_eq!(kfm.animations[0].transitions[0].text_keys[0].event_code, 806007);
    }

    #[test]
    fn consumes_intermediate_anims() {
        let mut b = minimal();
        let last = b.len() - 12; // transition ref + type + unknown int 3
        b.truncate(last);
        b.extend_from_slice(&101010i32.to_le_bytes());
        b.extend_from_slice(&2i32.to_le_bytes()); // type != 5
        b.extend_from_slice(&0.2f32.to_le_bytes());
        b.extend_from_slice(&1i32.to_le_bytes()); // one intermediate anim
        for s in ["end", "start"] {
            b.extend_from_slice(&(s.len() as i32).to_le_bytes());
            b.extend_from_slice(s.as_bytes());
        }
        b.extend_from_slice(&0i32.to_le_bytes()); // text key pairs
        b.extend_from_slice(&0i32.to_le_bytes()); // unknown int 3
        let kfm = parse_kfm(&b).unwrap();
        let trans = &kfm.animations[0].transitions[0];
        assert_eq!(trans.duration, Some(0.2));
        assert_eq!(trans.intermediate_anims.len(), 1);
        assert_eq!(trans.intermediate_anims[0].end_event, "end");
        assert_eq!(trans.intermediate_anims[0].start_event, "start");
    }

    #[test]
    fn parses_legacy_124b() {
        let mut b = Vec::new();
        b.extend_from_slice(b";Gamebryo KFM File Version 1.2.4b\n");
        for s in ["RouGaianMaria.nif", "Bip01"] {
            b.extend_from_slice(&(s.len() as i32).to_le_bytes());
            b.extend_from_slice(s.as_bytes());
        }
        b.extend_from_slice(&1i32.to_le_bytes());
        b.extend_from_slice(&0i32.to_le_bytes());
        b.extend_from_slice(&0.25f32.to_le_bytes());
        b.extend_from_slice(&0.25f32.to_le_bytes());
        b.extend_from_slice(&1i32.to_le_bytes()); // one animation
        b.extend_from_slice(&0i32.to_le_bytes()); // event code
        for s in ["NormalStand", "RouGaianMaria_Bip01_Nor.kf"] {
            b.extend_from_slice(&(s.len() as i32).to_le_bytes());
            b.extend_from_slice(s.as_bytes());
        }
        b.extend_from_slice(&0i32.to_le_bytes()); // index
        b.extend_from_slice(&0i32.to_le_bytes()); // no transitions
        b.extend_from_slice(&0i32.to_le_bytes()); // unknown int 3
        let kfm = parse_kfm(&b).unwrap();
        assert_eq!(kfm.version_kind, KfmVersion::V124b);
        assert_eq!(kfm.unknown_byte, 0);
        assert_eq!(kfm.animations[0].name.as_deref(), Some("NormalStand"));
        assert_eq!(kfm.animations[0].kf_file_name, "RouGaianMaria_Bip01_Nor.kf");
    }

    #[test]
    fn rejects_bad_header_and_version() {
        assert_eq!(parse_kfm(b"nope").unwrap_err(), KfmError::BadHeader);
        let mut b = minimal();
        let bad = b";Gamebryo KFM File Version 2.2.0.0b\n";
        b.splice(..36, bad.iter().copied());
        assert!(matches!(
            parse_kfm(&b),
            Err(KfmError::UnsupportedVersion(_))
        ));
    }
}
