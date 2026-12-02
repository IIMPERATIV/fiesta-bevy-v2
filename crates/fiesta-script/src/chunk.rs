//! Lua 5.2.2 precompiled chunk reader.
//!
//! Pure `&[u8]` in, typed `Chunk` or typed `ScriptError` out. No Bevy, no
//! filesystem access. The dump order follows Lua 5.2.2 `lundump.c` exactly:
//! header; function = linedefined, lastlinedefined, numparams, is_vararg,
//! maxstacksize, code, constants, protos, upvalues, debug.
//!
//! Unknown or malformed bytes are errors, never skipped.

use std::fmt;

const SIGNATURE: &[u8; 4] = b"\x1bLua";
const TAIL: &[u8; 6] = b"\x19\x93\r\n\x1a\n";
const VERSION_52: u8 = 0x52;

/// Lua 5.2.2 opcodes in enum order (`lopcodes.h`, 5.2.2).
pub const OPCODE_NAMES: [&str; 40] = [
    "MOVE", "LOADK", "LOADKX", "LOADBOOL", "LOADNIL", "GETUPVAL", "GETTABUP",
    "GETTABLE", "SETTABUP", "SETUPVAL", "SETTABLE", "NEWTABLE", "SELF", "ADD",
    "SUB", "MUL", "DIV", "MOD", "POW", "UNM", "NOT", "LEN", "CONCAT", "JMP",
    "EQ", "LT", "LE", "TEST", "TESTSET", "CALL", "TAILCALL", "RETURN",
    "FORLOOP", "FORPREP", "TFORCALL", "TFORLOOP", "SETLIST", "CLOSURE",
    "VARARG", "EXTRAARG",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScriptError {
    BadSignature,
    BadVersion(u8),
    BadFormat(u8),
    BadEndian(u8),
    BadHeaderSizes,
    BadNumberFormat,
    BadTail,
    Truncated,
    NegativeCount,
    InvalidBool(u8),
    UnknownConstantTag(u8),
    UnknownOpcode(u8),
    CallNonFunction,
    BadPc,
    MissingChild(usize),
    StepBudgetExceeded,
    BadForValue,
    InvalidTableKey,
    UnknownHostCall(String),
    /// A required argument of a typed engine call was absent or of the wrong
    /// type. No default value is substituted.
    MissingArgument { function: String, index: usize },
    /// A measured `c*` call that the bridge has not classified. Loud by
    /// design: a new name must get a behaviour, not a fallthrough.
    UnsupportedCall { function: String },
    /// A query (`cGet*`/`cIs*`) that has no backing state yet. Returning `0`
    /// would be a silent lie, so the script sees the gap instead.
    MissingWorldState { function: String },
    MissingModule(String),
    IoError(String),
}

impl fmt::Display for ScriptError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadSignature => write!(f, "not a Lua precompiled chunk"),
            Self::BadVersion(v) => write!(f, "unsupported Lua version 0x{v:02X}, expected 0x52"),
            Self::BadFormat(v) => write!(f, "unsupported Lua chunk format {v}"),
            Self::BadEndian(v) => write!(f, "unsupported Lua chunk endianness {v}"),
            Self::BadHeaderSizes => write!(f, "unsupported Lua header sizes"),
            Self::BadNumberFormat => write!(f, "unsupported Lua number format"),
            Self::BadTail => write!(f, "bad LUAC tail"),
            Self::Truncated => write!(f, "truncated Lua chunk"),
            Self::NegativeCount => write!(f, "negative count in Lua chunk"),
            Self::InvalidBool(v) => write!(f, "invalid boolean byte {v}"),
            Self::UnknownConstantTag(v) => write!(f, "unknown constant tag {v}"),
            Self::UnknownOpcode(v) => write!(f, "unsupported Lua opcode {v}"),
            Self::CallNonFunction => write!(f, "attempt to call a non-function value"),
            Self::BadPc => write!(f, "jump outside function code"),
            Self::MissingChild(v) => write!(f, "missing child prototype {v}"),
            Self::StepBudgetExceeded => write!(f, "script step budget exceeded"),
            Self::BadForValue => write!(f, "numeric for value is not a number"),
            Self::InvalidTableKey => write!(f, "nil table key"),
            Self::UnknownHostCall(name) => write!(f, "unmapped engine call {name}"),
            Self::MissingArgument { function, index } => {
                write!(f, "missing argument {index} of engine call {function}")
            }
            Self::UnsupportedCall { function } => {
                write!(f, "engine call {function} has no classified behaviour")
            }
            Self::MissingWorldState { function } => {
                write!(f, "engine call {function} has no world state to answer from")
            }
            Self::MissingModule(name) => write!(f, "script module {name} not found"),
            Self::IoError(message) => write!(f, "script I/O error: {message}"),
        }
    }
}

impl std::error::Error for ScriptError {}

#[derive(Clone, Debug, PartialEq)]
pub enum Constant {
    Nil,
    Bool(bool),
    Number(f64),
    /// `None` is the Lua `NULL` string written by `LoadString` for size 0.
    Str(Option<String>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UpvalueDesc {
    pub instack: u8,
    pub idx: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Local {
    pub name: Option<String>,
    pub startpc: i32,
    pub endpc: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Proto {
    pub linedefined: i32,
    pub lastlinedefined: i32,
    pub numparams: u8,
    pub is_vararg: bool,
    pub maxstacksize: u8,
    pub code: Vec<u32>,
    pub constants: Vec<Constant>,
    pub protos: Vec<Proto>,
    pub upvalues: Vec<UpvalueDesc>,
    pub source: Option<String>,
    pub lineinfo: Vec<i32>,
    pub locals: Vec<Local>,
    pub upvalue_names: Vec<Option<String>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Chunk {
    pub root: Proto,
}

impl Chunk {
    /// All prototypes in preorder, root first.
    pub fn functions(&self) -> impl Iterator<Item = &Proto> {
        fn walk<'a>(p: &'a Proto, out: &mut Vec<&'a Proto>) {
            out.push(p);
            for child in &p.protos {
                walk(child, out);
            }
        }
        let mut all = Vec::new();
        walk(&self.root, &mut all);
        all.into_iter()
    }
}

pub fn opcode_name(op: u8) -> &'static str {
    OPCODE_NAMES.get(op as usize).copied().unwrap_or("UNKNOWN")
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], ScriptError> {
        let end = self.pos.checked_add(n).ok_or(ScriptError::Truncated)?;
        if end > self.data.len() {
            return Err(ScriptError::Truncated);
        }
        let slice = &self.data[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    fn byte(&mut self) -> Result<u8, ScriptError> {
        Ok(self.take(1)?[0])
    }

    fn i32le(&mut self) -> Result<i32, ScriptError> {
        let b = self.take(4)?;
        Ok(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn u32le(&mut self) -> Result<u32, ScriptError> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn f64le(&mut self) -> Result<f64, ScriptError> {
        let b = self.take(8)?;
        Ok(f64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    /// `size_t` is 4 bytes in every supported chunk (validated in the header).
    fn size(&mut self) -> Result<usize, ScriptError> {
        Ok(self.u32le()? as usize)
    }

    fn lua_string(&mut self) -> Result<Option<String>, ScriptError> {
        let size = self.size()?;
        if size == 0 {
            return Ok(None);
        }
        let bytes = self.take(size)?;
        // Lua script strings on these clients are CP949 in places. Keep the
        // bytes readable with a lossy decode; the VM compares by decoded value.
        Ok(Some(String::from_utf8_lossy(&bytes[..size - 1]).into_owned()))
    }

    fn count_i32(&mut self, min_item_bytes: usize) -> Result<usize, ScriptError> {
        let n = self.i32le()?;
        self.count(n, min_item_bytes)
    }

    /// Reject counts that cannot fit in the remaining bytes before allocating.
    fn count(&self, n: i32, min_item_bytes: usize) -> Result<usize, ScriptError> {
        if n < 0 {
            return Err(ScriptError::NegativeCount);
        }
        let n = n as usize;
        let remaining = self.data.len().saturating_sub(self.pos);
        if n > remaining / min_item_bytes {
            return Err(ScriptError::Truncated);
        }
        Ok(n)
    }
}

fn parse_header(r: &mut Reader<'_>) -> Result<(), ScriptError> {
    if r.take(4)? != SIGNATURE {
        return Err(ScriptError::BadSignature);
    }
    let version = r.byte()?;
    if version != VERSION_52 {
        return Err(ScriptError::BadVersion(version));
    }
    let format = r.byte()?;
    if format != 0 {
        return Err(ScriptError::BadFormat(format));
    }
    let endian = r.byte()?;
    if endian != 1 {
        return Err(ScriptError::BadEndian(endian));
    }
    let sizes = [r.byte()?, r.byte()?, r.byte()?, r.byte()?];
    if sizes != [4, 4, 4, 8] {
        return Err(ScriptError::BadHeaderSizes);
    }
    let integral = r.byte()?;
    if integral != 0 {
        return Err(ScriptError::BadNumberFormat);
    }
    if r.take(6)? != TAIL {
        return Err(ScriptError::BadTail);
    }
    Ok(())
}

fn parse_function(r: &mut Reader<'_>) -> Result<Proto, ScriptError> {
    let linedefined = r.i32le()?;
    let lastlinedefined = r.i32le()?;
    let numparams = r.byte()?;
    let is_vararg = match r.byte()? {
        0 => false,
        1 => true,
        v => return Err(ScriptError::InvalidBool(v)),
    };
    let maxstacksize = r.byte()?;

    let ncode = r.count_i32(4)?;
    let mut code = Vec::with_capacity(ncode);
    for _ in 0..ncode {
        code.push(r.u32le()?);
    }

    let nk = r.count_i32(1)?;
    let mut constants = Vec::with_capacity(nk);
    for _ in 0..nk {
        let tag = r.byte()?;
        constants.push(match tag {
            0 => Constant::Nil,
            1 => Constant::Bool(match r.byte()? {
                0 => false,
                1 => true,
                v => return Err(ScriptError::InvalidBool(v)),
            }),
            3 => Constant::Number(r.f64le()?),
            4 => Constant::Str(r.lua_string()?),
            other => return Err(ScriptError::UnknownConstantTag(other)),
        });
    }

    // 5.2.2 loads child prototypes inside LoadConstants, before upvalues.
    let nprotos = r.count_i32(1)?;
    let mut protos = Vec::with_capacity(nprotos);
    for _ in 0..nprotos {
        protos.push(parse_function(r)?);
    }

    let nups = r.count_i32(2)?;
    let mut upvalues = Vec::with_capacity(nups);
    for _ in 0..nups {
        upvalues.push(UpvalueDesc {
            instack: r.byte()?,
            idx: r.byte()?,
        });
    }

    let source = r.lua_string()?;
    let nline = r.count_i32(4)?;
    let mut lineinfo = Vec::with_capacity(nline);
    for _ in 0..nline {
        lineinfo.push(r.i32le()?);
    }

    let nloc = r.count_i32(12)?;
    let mut locals = Vec::with_capacity(nloc);
    for _ in 0..nloc {
        locals.push(Local {
            name: r.lua_string()?,
            startpc: r.i32le()?,
            endpc: r.i32le()?,
        });
    }

    let nupnames = r.count_i32(4)?;
    let mut upvalue_names = Vec::with_capacity(nupnames);
    for _ in 0..nupnames {
        upvalue_names.push(r.lua_string()?);
    }

    Ok(Proto {
        linedefined,
        lastlinedefined,
        numparams,
        is_vararg,
        maxstacksize,
        code,
        constants,
        protos,
        upvalues,
        source,
        lineinfo,
        locals,
        upvalue_names,
    })
}

/// Parse one Lua 5.2.2 precompiled chunk.
pub fn parse_chunk(bytes: &[u8]) -> Result<Chunk, ScriptError> {
    let mut r = Reader::new(bytes);
    parse_header(&mut r)?;
    Ok(Chunk {
        root: parse_function(&mut r)?,
    })
}
