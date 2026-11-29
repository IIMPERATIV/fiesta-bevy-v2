//! Reader for Fiesta Online `.shn` data tables.
//!
//! Layout (verified against 464 tables in `COMPACT`): 32-byte crypt header,
//! `u32` total length at 0x20, payload from 0x24 to `total`. The payload is
//! XOR-encrypted with a rolling key derived from the byte index; the same
//! routine encrypts and decrypts. After decryption: `u32` header, `u32`
//! record count, `u32` record length, `u32` column count, then one
//! `[48-byte name, u32 type, i32 length]` per column and one row per record.
//! Each row starts with a `u16` marker followed by `sum(lengths)` bytes of
//! typed values. `record_length == 2 + sum(lengths)` holds for every table.
//!
//! Strings are read as fixed `length` bytes and cut at the first NUL. Text
//! tables such as `KingdomQuestDesc.shn` use type 26 with `length = 1` as a
//! character pool; the fixed-field reading keeps the row offsets exact.
//!
//! CP949 / Big5 decoding of non-ASCII text is M5.2. ASCII identifiers
//! (`InxName`, `FileName`, `MapName`, column names) are unaffected.

use std::collections::HashMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use encoding_rs::{BIG5, EUC_KR};

pub mod quest;
pub mod values;

const MAX_ITEMS: usize = 1_000_000;
const MAX_STRING: usize = 1 << 20;

/// Text codepage of an SHN table. The 2016 client uses CP949 (EUC-KR,
/// Windows-949), the 2008 HK release uses Big5. Column names and the usual
/// identifiers (`InxName`, `FileName`, `MapName`) are ASCII in both.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShnEncoding {
    #[default]
    Cp949,
    Big5,
    Utf8,
    Latin1,
}

impl ShnEncoding {
    pub fn decode(self, bytes: &[u8]) -> String {
        match self {
            Self::Cp949 => EUC_KR.decode(bytes).0.into_owned(),
            Self::Big5 => BIG5.decode(bytes).0.into_owned(),
            Self::Utf8 => String::from_utf8_lossy(bytes).into_owned(),
            Self::Latin1 => bytes.iter().map(|&b| b as char).collect(),
        }
    }
}

impl fmt::Display for ShnEncoding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Cp949 => "cp949",
            Self::Big5 => "big5",
            Self::Utf8 => "utf8",
            Self::Latin1 => "latin1",
        })
    }
}

impl FromStr for ShnEncoding {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.to_ascii_lowercase().as_str() {
            "cp949" | "euc-kr" | "euckr" | "949" => Ok(Self::Cp949),
            "big5" | "big-5" => Ok(Self::Big5),
            "utf8" | "utf-8" => Ok(Self::Utf8),
            "latin1" | "latin-1" | "iso-8859-1" => Ok(Self::Latin1),
            other => Err(format!(
                "unknown SHN encoding {other} (use cp949, big5, utf8 or latin1)"
            )),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShnError {
    TooShort(usize),
    BadLength { declared: usize, available: usize },
    BadColumnLength(i32),
    BadRecordLength { declared: u32, computed: u32 },
    UnknownType(u32),
    TooManyItems(usize),
    Eof { at: usize, wanted: usize, len: usize },
    TrailingBytes(usize),
    Io(String),
}

impl fmt::Display for ShnError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooShort(n) => write!(f, "SHN file too short ({n} bytes)"),
            Self::BadLength { declared, available } => write!(
                f,
                "SHN declared length {declared} exceeds available {available} bytes"
            ),
            Self::BadColumnLength(n) => write!(f, "implausible SHN column length {n}"),
            Self::BadRecordLength { declared, computed } => write!(
                f,
                "SHN record length {declared} does not match columns ({computed})"
            ),
            Self::UnknownType(t) => write!(f, "unknown SHN column type {t}"),
            Self::TooManyItems(n) => write!(f, "implausible SHN item count {n}"),
            Self::Eof { at, wanted, len } => {
                write!(f, "unexpected end of SHN: wanted {wanted} bytes at {at}, file is {len}")
            }
            Self::TrailingBytes(n) => write!(f, "{n} trailing bytes after SHN rows"),
            Self::Io(s) => write!(f, "SHN I/O error: {s}"),
        }
    }
}

impl std::error::Error for ShnError {}

/// The rolling XOR used by Fiesta SHN files. Symmetrical: applying it twice
/// returns the original bytes.
pub fn crypt(data: &mut [u8]) {
    let len = data.len();
    let mut num = (len & 0xFF) as u8;
    for i in (0..len).rev() {
        data[i] ^= num;
        let mut k = ((i & 0xFF) & 15) as u8;
        k = k.wrapping_add(0x55);
        k ^= (((i & 0xFF) as u8).wrapping_mul(11)) & 0xFF;
        k ^= num;
        k ^= 0xAA;
        num = k;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShnType {
    U8,
    I8,
    U16,
    I16,
    U32,
    I32,
    U64,
    F32,
    Str,
}

impl ShnType {
    fn from_code(code: u32) -> Result<Self, ShnError> {
        Ok(match code {
            20 => Self::I8,
            1 | 12 | 16 => Self::U8,
            2 => Self::U16,
            13 | 21 => Self::I16,
            3 | 11 | 18 | 27 | 10 => Self::U32,
            22 => Self::I32,
            5 => Self::F32,
            29 => Self::U64,
            9 | 24 | 26 => Self::Str,
            other => return Err(ShnError::UnknownType(other)),
        })
    }
}

#[derive(Debug, Clone)]
pub struct ShnColumn {
    pub name: String,
    pub code: u32,
    pub kind: ShnType,
    pub length: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ShnValue {
    U8(u8),
    I8(i8),
    U16(u16),
    I16(i16),
    U32(u32),
    I32(i32),
    U64(u64),
    F32(f32),
    Str(String),
    /// A declared column whose bytes are absent from this row. The SHN
    /// Editor keeps type-29 column descriptors but writes no bytes for them.
    /// This is not a zero value and must never be reported as one.
    Unstored,
}

impl ShnValue {
    pub fn as_f64(&self) -> Option<f64> {
        Some(match self {
            Self::U8(v) => *v as f64,
            Self::I8(v) => *v as f64,
            Self::U16(v) => *v as f64,
            Self::I16(v) => *v as f64,
            Self::U32(v) => *v as f64,
            Self::I32(v) => *v as f64,
            Self::U64(v) => *v as f64,
            Self::F32(v) => *v as f64,
            Self::Str(_) | Self::Unstored => return None,
        })
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn display(&self) -> String {
        match self {
            Self::U8(v) => v.to_string(),
            Self::I8(v) => v.to_string(),
            Self::U16(v) => v.to_string(),
            Self::I16(v) => v.to_string(),
            Self::U32(v) => v.to_string(),
            Self::I32(v) => v.to_string(),
            Self::U64(v) => v.to_string(),
            Self::F32(v) => format!("{v:.4}"),
            Self::Str(s) => s.clone(),
            Self::Unstored => "(not stored)".to_string(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ShnRow {
    pub marker: u16,
    pub values: Vec<ShnValue>,
}

#[derive(Debug, Clone)]
pub struct ShnTable {
    pub name: String,
    pub header: u32,
    pub record_length: u32,
    pub encoding: ShnEncoding,
    pub columns: Vec<ShnColumn>,
    pub rows: Vec<ShnRow>,
    /// Text-pool tables (`KingdomQuestDesc`, `NpcDialogData`, ...) keep a
    /// large string block after the typed rows. It is stored raw; decoding it
    /// is M5.2.
    pub tail: Vec<u8>,
}

impl ShnTable {
    pub fn column(&self, name: &str) -> Option<usize> {
        self.columns
            .iter()
            .position(|column| column.name.eq_ignore_ascii_case(name))
    }

    pub fn value(&self, row: usize, column: &str) -> Option<&ShnValue> {
        let index = self.column(column)?;
        self.rows.get(row)?.values.get(index)
    }

    pub fn column_names(&self) -> Vec<&str> {
        self.columns.iter().map(|column| column.name.as_str()).collect()
    }
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
    encoding: ShnEncoding,
}

impl<'a> Reader<'a> {
    fn new(data: &'a [u8], encoding: ShnEncoding) -> Self {
        Self {
            data,
            pos: 0,
            encoding,
        }
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], ShnError> {
        let end = self.pos.checked_add(n).ok_or(ShnError::Eof {
            at: self.pos,
            wanted: n,
            len: self.data.len(),
        })?;
        if end > self.data.len() {
            return Err(ShnError::Eof {
                at: self.pos,
                wanted: n,
                len: self.data.len(),
            });
        }
        let slice = &self.data[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    fn u16(&mut self) -> Result<u16, ShnError> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }

    fn u32(&mut self) -> Result<u32, ShnError> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    fn i32(&mut self) -> Result<i32, ShnError> {
        Ok(i32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    fn count(&mut self) -> Result<usize, ShnError> {
        let n = self.u32()? as usize;
        if n > MAX_ITEMS {
            return Err(ShnError::TooManyItems(n));
        }
        Ok(n)
    }

    fn fixed_string(&mut self, length: usize) -> Result<String, ShnError> {
        let bytes = self.take(length)?;
        let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
        Ok(self.encoding.decode(&bytes[..end]))
    }

    /// Read one value using the *stored* width for this row. A zero width
    /// is an absent value, never a typed zero (D0061 / F1.5).
    fn value_with_width(
        &mut self,
        column: &ShnColumn,
        width: usize,
    ) -> Result<ShnValue, ShnError> {
        if width == 0 {
            return Ok(ShnValue::Unstored);
        }
        Ok(match column.kind {
            ShnType::U8 => ShnValue::U8(self.take(1)?[0]),
            ShnType::I8 => ShnValue::I8(self.take(1)?[0] as i8),
            ShnType::U16 => ShnValue::U16(self.u16()?),
            ShnType::I16 => ShnValue::I16(i16::from_le_bytes(self.take(2)?.try_into().unwrap())),
            ShnType::U32 => ShnValue::U32(self.u32()?),
            ShnType::I32 => ShnValue::I32(self.i32()?),
            ShnType::U64 => ShnValue::U64(u64::from_le_bytes(self.take(8)?.try_into().unwrap())),
            ShnType::F32 => ShnValue::F32(f32::from_le_bytes(self.take(4)?.try_into().unwrap())),
            ShnType::Str => ShnValue::Str(self.fixed_string(width)?),
        })
    }
}

/// Stored widths for one row. The `u16` row marker is authoritative: the
/// SHN Editor does not write bytes for type-29 columns even though it keeps
/// their descriptors and the declared record length. Other tables really do
/// store 8 bytes for type 29, so this decision must be made per row, not by
/// a global "type 29 is empty" rule.
fn widths_for_row(
    columns: &[ShnColumn],
    declared_width: usize,
    marker: u16,
    record_length: u32,
) -> Result<Vec<usize>, ShnError> {
    let stored = marker as usize;
    let mut widths: Vec<usize> = columns.iter().map(|column| column.length).collect();
    if stored == declared_width {
        return Ok(widths);
    }
    // Text-pool tables (type 26, `length = 1`) store a larger marker than
    // the declared widths: the extra bytes are the raw text for that row.
    // They remain in `ShnTable::tail`, exactly as before. Only a *smaller*
    // marker needs the type-29 correction.
    if stored > declared_width {
        return Ok(widths);
    }
    let mut deficit = declared_width - stored;
    for (column, width) in columns.iter().zip(widths.iter_mut()) {
        if deficit == 0 {
            break;
        }
        if column.code == 29 && *width >= deficit {
            *width -= deficit;
            deficit = 0;
        }
    }
    if deficit != 0 || 2 + widths.iter().sum::<usize>() != stored {
        return Err(ShnError::BadRecordLength {
            declared: record_length,
            computed: stored as u32,
        });
    }
    Ok(widths)
}

/// Parse one `.shn` file with the 2016 client codepage. `name` is only used
/// for diagnostics.
pub fn parse_shn(data: &[u8], name: &str) -> Result<ShnTable, ShnError> {
    parse_shn_with_encoding(data, name, ShnEncoding::default())
}

/// Parse one `.shn` file with an explicit text codepage.
pub fn parse_shn_with_encoding(
    data: &[u8],
    name: &str,
    encoding: ShnEncoding,
) -> Result<ShnTable, ShnError> {
    if data.len() < 36 {
        return Err(ShnError::TooShort(data.len()));
    }
    let declared = u32::from_le_bytes(data[32..36].try_into().unwrap()) as usize;
    if declared < 36 || declared > data.len() {
        return Err(ShnError::BadLength {
            declared,
            available: data.len(),
        });
    }
    let mut payload = data[36..declared].to_vec();
    crypt(&mut payload);

    let mut reader = Reader::new(&payload, encoding);
    let header = reader.u32()?;
    let record_count = reader.count()?;
    let record_length = reader.u32()?;
    let column_count = reader.count()?;

    let mut columns = Vec::with_capacity(column_count);
    for _ in 0..column_count {
        let name_bytes = reader.take(48)?;
        let end = name_bytes.iter().position(|&b| b == 0).unwrap_or(48);
        let column_name = String::from_utf8_lossy(&name_bytes[..end]).into_owned();
        let code = reader.u32()?;
        let length = reader.i32()?;
        if length < 0 || length as usize > MAX_STRING {
            return Err(ShnError::BadColumnLength(length));
        }
        columns.push(ShnColumn {
            name: column_name,
            code,
            kind: ShnType::from_code(code)?,
            length: length as usize,
        });
    }

    let computed = 2 + columns.iter().map(|column| column.length).sum::<usize>();
    if computed != record_length as usize {
        return Err(ShnError::BadRecordLength {
            declared: record_length,
            computed: computed as u32,
        });
    }

    let has_text_pool = columns.iter().any(|column| column.code == 26);
    let mut rows = Vec::with_capacity(record_count);
    let mut row_text = Vec::new();
    for _ in 0..record_count {
        let marker = reader.u16()?;
        let widths = widths_for_row(&columns, computed, marker, record_length)?;
        let stored_width = 2 + widths.iter().sum::<usize>();
        let mut values = Vec::with_capacity(columns.len());
        for (column, width) in columns.iter().zip(widths) {
            values.push(reader.value_with_width(column, width)?);
        }
        // Type-26 text columns declare one byte but store the whole string
        // inside the row. The marker gives the real width; skipping it keeps
        // the next row aligned instead of reading its marker from prose.
        let skip = (marker as usize).saturating_sub(stored_width);
        if skip > 0 {
            row_text.extend_from_slice(reader.take(skip)?);
        }
        rows.push(ShnRow { marker, values });
    }
    let mut tail = row_text;
    if reader.pos < payload.len() {
        if !has_text_pool {
            return Err(ShnError::TrailingBytes(payload.len() - reader.pos));
        }
        tail.extend_from_slice(&payload[reader.pos..]);
    }

    Ok(ShnTable {
        name: name.to_string(),
        header,
        record_length,
        encoding,
        columns,
        rows,
        tail,
    })
}

#[derive(Debug, Clone, Default)]
pub struct ScanReport {
    pub files: usize,
    pub parsed: usize,
    pub rows: usize,
    pub columns: usize,
    pub failed: Vec<(PathBuf, String)>,
    /// Tables whose rows are followed by a raw text pool.
    pub tailed: Vec<String>,
}

/// Lazily-loaded registry over one or more SHN roots (client `ressystem`,
/// server `9Data/Shine`, ...). The first root wins on duplicate names.
#[derive(Debug, Clone, Default)]
pub struct ShnRegistry {
    pub roots: Vec<PathBuf>,
    pub encoding: ShnEncoding,
    pub tables: HashMap<String, ShnTable>,
}

impl ShnRegistry {
    pub fn new(roots: Vec<PathBuf>) -> Self {
        Self {
            roots,
            encoding: ShnEncoding::default(),
            tables: HashMap::new(),
        }
    }

    pub fn with_encoding(roots: Vec<PathBuf>, encoding: ShnEncoding) -> Self {
        Self {
            roots,
            encoding,
            tables: HashMap::new(),
        }
    }

    pub fn from_root(root: impl Into<PathBuf>) -> Self {
        Self::new(vec![root.into()])
    }

    pub fn load(&mut self, path: &Path) -> Result<(), ShnError> {
        let data = std::fs::read(path).map_err(|err| ShnError::Io(err.to_string()))?;
        let stem = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("table")
            .to_string();
        let table = parse_shn_with_encoding(&data, &stem, self.encoding)?;
        self.tables.entry(stem.to_ascii_lowercase()).or_insert(table);
        Ok(())
    }

    pub fn scan(&mut self) -> ScanReport {
        let mut report = ScanReport::default();
        let mut files = Vec::new();
        for root in &self.roots {
            collect_shn(root, &mut files);
        }
        files.sort();
        report.files = files.len();
        for path in files {
            match self.load(&path) {
                Ok(()) => report.parsed += 1,
                Err(err) => report.failed.push((path, err.to_string())),
            }
        }
        for table in self.tables.values() {
            report.rows += table.rows.len();
            report.columns += table.columns.len();
            if !table.tail.is_empty() {
                report.tailed.push(table.name.clone());
            }
        }
        report
    }

    pub fn table(&self, name: &str) -> Option<&ShnTable> {
        self.tables.get(&name.to_ascii_lowercase())
    }

    pub fn len(&self) -> usize {
        self.tables.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tables.is_empty()
    }
}

fn collect_shn(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_shn(&path, out);
        } else if path
            .extension()
            .and_then(|ext| ext.to_str())
            .map(|ext| ext.eq_ignore_ascii_case("shn"))
            .unwrap_or(false)
        {
            out.push(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build an encrypted SHN file from a cleartext payload.
    fn wrap(payload: &[u8]) -> Vec<u8> {
        let total = 36 + payload.len();
        let mut out = vec![0u8; 32];
        out.extend_from_slice(&(total as u32).to_le_bytes());
        let mut body = payload.to_vec();
        crypt(&mut body);
        out.extend_from_slice(&body);
        out
    }

    fn column(name: &str, code: u32, length: i32) -> Vec<u8> {
        let mut out = vec![0u8; 48];
        let bytes = name.as_bytes();
        out[..bytes.len()].copy_from_slice(bytes);
        out.extend_from_slice(&code.to_le_bytes());
        out.extend_from_slice(&length.to_le_bytes());
        out
    }

    fn table_payload(columns: &[Vec<u8>], rows: &[Vec<u8>]) -> Vec<u8> {
        let mut out = Vec::new();
        let record_length = 2 + columns.iter().map(|c| i32::from_le_bytes(c[52..56].try_into().unwrap()) as usize).sum::<usize>();
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&(rows.len() as u32).to_le_bytes());
        out.extend_from_slice(&(record_length as u32).to_le_bytes());
        out.extend_from_slice(&(columns.len() as u32).to_le_bytes());
        for c in columns {
            out.extend_from_slice(c);
        }
        for r in rows {
            out.extend_from_slice(&(r.len() as u16 + 2).to_le_bytes());
            out.extend_from_slice(r);
        }
        out
    }

    #[test]
    fn crypt_is_symmetrical() {
        let original = b"Fiesta SHN rolling XOR".to_vec();
        let mut data = original.clone();
        crypt(&mut data);
        assert_ne!(data, original);
        crypt(&mut data);
        assert_eq!(data, original);
    }

    #[test]
    fn parses_minimal_table() {
        let columns = vec![column("ID", 3, 4), column("InxName", 9, 16)];
        let mut row = 7u32.to_le_bytes().to_vec();
        let mut name = vec![0u8; 16];
        name[..6].copy_from_slice(b"Slime\0");
        row.extend_from_slice(&name);
        let data = wrap(&table_payload(&columns, &[row.clone(), row]));
        let table = parse_shn(&data, "Mini").unwrap();
        assert_eq!(table.rows.len(), 2);
        assert_eq!(table.columns.len(), 2);
        assert_eq!(table.value(0, "ID"), Some(&ShnValue::U32(7)));
        assert_eq!(table.value(1, "InxName"), Some(&ShnValue::Str("Slime".into())));
        assert_eq!(table.record_length, 22);
    }

    #[test]
    fn type29_column_without_stored_bytes_is_unstored() {
        let columns = vec![column("ActionCostGrade", 29, 8), column("AuctionValue", 1, 1)];
        let mut payload = Vec::new();
        payload.extend_from_slice(&0u32.to_le_bytes());
        payload.extend_from_slice(&1u32.to_le_bytes()); // one row
        payload.extend_from_slice(&11u32.to_le_bytes()); // declared width
        payload.extend_from_slice(&(columns.len() as u32).to_le_bytes());
        for c in &columns {
            payload.extend_from_slice(c);
        }
        payload.extend_from_slice(&3u16.to_le_bytes()); // stored width, not 11
        payload.push(7); // AuctionValue
        let table = parse_shn(&wrap(&payload), "AuctionCost").unwrap();
        assert_eq!(
            table.value(0, "ActionCostGrade"),
            Some(&ShnValue::Unstored)
        );
        assert_eq!(table.value(0, "AuctionValue"), Some(&ShnValue::U8(7)));
        assert_eq!(table.rows[0].marker, 3);
    }

    #[test]
    fn parses_every_column_type() {
        let columns = vec![
            column("a", 1, 1),
            column("b", 20, 1),
            column("c", 2, 2),
            column("d", 21, 2),
            column("e", 29, 8),
            column("f", 10, 4),
            column("g", 5, 4),
            column("h", 26, 4),
        ];
        let mut row = Vec::new();
        row.push(7u8);
        row.push((-3i8) as u8);
        row.extend_from_slice(&513u16.to_le_bytes());
        row.extend_from_slice(&(-12i16).to_le_bytes());
        row.extend_from_slice(&9u64.to_le_bytes());
        row.extend_from_slice(&42u32.to_le_bytes());
        row.extend_from_slice(&1.5f32.to_le_bytes());
        row.extend_from_slice(b"ab\0\0");
        let data = wrap(&table_payload(&columns, &[row]));
        let table = parse_shn(&data, "Types").unwrap();
        assert_eq!(table.value(0, "a"), Some(&ShnValue::U8(7)));
        assert_eq!(table.value(0, "b"), Some(&ShnValue::I8(-3)));
        assert_eq!(table.value(0, "c"), Some(&ShnValue::U16(513)));
        assert_eq!(table.value(0, "d"), Some(&ShnValue::I16(-12)));
        assert_eq!(table.value(0, "e"), Some(&ShnValue::U64(9)));
        assert_eq!(table.value(0, "f"), Some(&ShnValue::U32(42)));
        assert_eq!(table.value(0, "g"), Some(&ShnValue::F32(1.5)));
        assert_eq!(table.value(0, "h"), Some(&ShnValue::Str("ab".into())));
    }

    #[test]
    fn empty_table_is_valid() {
        let columns = vec![column("ID", 3, 4)];
        let data = wrap(&table_payload(&columns, &[]));
        let table = parse_shn(&data, "Empty").unwrap();
        assert!(table.rows.is_empty());
    }

    #[test]
    fn decodes_cp949_and_big5() {
        // CP949 bytes for the Korean name of Slime.
        let columns = vec![column("Name", 9, 8)];
        let mut row = vec![0u8; 8];
        row[..6].copy_from_slice(&[0xBD, 0xBD, 0xB6, 0xF3, 0xC0, 0xD3]);
        let data = wrap(&table_payload(&columns, &[row]));
        let cp949 = parse_shn_with_encoding(&data, "Ko", ShnEncoding::Cp949).unwrap();
        assert_eq!(
            cp949.value(0, "Name").and_then(ShnValue::as_str),
            Some("\u{c2ac}\u{b77c}\u{c784}")
        );
        let big5 = parse_shn_with_encoding(&data, "Ko", ShnEncoding::Big5).unwrap();
        assert_ne!(
            big5.value(0, "Name").and_then(ShnValue::as_str),
            cp949.value(0, "Name").and_then(ShnValue::as_str)
        );
    }

    #[test]
    fn decodes_big5_from_the_hk_release() {
        // Big5 bytes for the traditional Chinese name of Slime.
        let columns = vec![column("Name", 9, 8)];
        let mut row = vec![0u8; 8];
        row[..6].copy_from_slice(&[0xA5, 0x76, 0xB5, 0xDC, 0xA9, 0x69]);
        let data = wrap(&table_payload(&columns, &[row]));
        let big5 = parse_shn_with_encoding(&data, "Hk", ShnEncoding::Big5).unwrap();
        assert_eq!(
            big5.value(0, "Name").and_then(ShnValue::as_str),
            Some("\u{53f2}\u{840a}\u{59c6}")
        );
        let cp949 = parse_shn(&data, "Hk").unwrap();
        assert_ne!(
            cp949.value(0, "Name").and_then(ShnValue::as_str),
            Some("\u{53f2}\u{840a}\u{59c6}")
        );
    }

    #[test]
    fn parses_encoding_names() {
        assert_eq!("cp949".parse::<ShnEncoding>().unwrap(), ShnEncoding::Cp949);
        assert_eq!("euc-kr".parse::<ShnEncoding>().unwrap(), ShnEncoding::Cp949);
        assert_eq!("BIG5".parse::<ShnEncoding>().unwrap(), ShnEncoding::Big5);
        assert_eq!("utf-8".parse::<ShnEncoding>().unwrap(), ShnEncoding::Utf8);
        assert!("shift-jis".parse::<ShnEncoding>().is_err());
    }

    #[test]
    fn rejects_bad_inputs() {
        assert!(matches!(parse_shn(b"short", "x"), Err(ShnError::TooShort(_))));
        let mut data = wrap(&table_payload(&[column("ID", 3, 4)], &[]));
        let bad = 999_999u32.to_le_bytes();
        data[32..36].copy_from_slice(&bad);
        assert!(matches!(
            parse_shn(&data, "x"),
            Err(ShnError::BadLength { .. })
        ));
        let columns = vec![column("ID", 99, 4)];
        let data = wrap(&table_payload(&columns, &[]));
        assert!(matches!(
            parse_shn(&data, "x"),
            Err(ShnError::UnknownType(99))
        ));
    }
}
