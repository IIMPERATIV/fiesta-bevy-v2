//! Small interpreter for the Lua 5.2 opcodes actually used by the shipped
//! client scripts (21 of 40). S1 goal: structural execution against a stub
//! host, with no unknown opcodes and no game data copied into the repo.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use crate::ScriptError;
use crate::chunk::{Chunk, Constant, Proto, opcode_name};
use crate::host::{EngineCall, EngineFn, ScriptHost};
use crate::registry::ScriptRegistry;
use crate::value::{NativeFn, Table, TableId, TableStore, Value};

const BITRK: usize = 1 << 8;
const OFFSET_SBX: isize = 131071;
const LFIELDS_PER_FLUSH: usize = 50;
const STEP_BUDGET: usize = 500_000;

// Lua 5.2.2 opcode numbers (lopcodes.h).
const OP_MOVE: u8 = 0;
const OP_LOADK: u8 = 1;
const OP_LOADBOOL: u8 = 3;
const OP_LOADNIL: u8 = 4;
const OP_GETUPVAL: u8 = 5;
const OP_GETTABUP: u8 = 6;
const OP_GETTABLE: u8 = 7;
const OP_SETTABUP: u8 = 8;
const OP_SETTABLE: u8 = 10;
const OP_NEWTABLE: u8 = 11;
const OP_ADD: u8 = 13;
const OP_SUB: u8 = 14;
const OP_LEN: u8 = 21;
const OP_JMP: u8 = 23;
const OP_EQ: u8 = 24;
const OP_LT: u8 = 25;
const OP_CALL: u8 = 29;
const OP_RETURN: u8 = 31;
const OP_FORLOOP: u8 = 32;
const OP_FORPREP: u8 = 33;
const OP_SETLIST: u8 = 36;
const OP_CLOSURE: u8 = 37;
const OP_VARARG: u8 = 38;

type Cell = Arc<Mutex<Value>>;

#[derive(Clone, Debug)]
struct Closure {
    proto: usize,
    upvalues: Vec<Cell>,
}

#[derive(Debug)]
struct Frame {
    func: usize, // closure id
    pc: usize,
    regs: Vec<Value>,
    upvalues: Vec<Cell>,
    varargs: Vec<Value>,
    top: usize,
    retbase: usize,
    nresults: Option<usize>, // None = multiple results
}

#[derive(Debug)]
struct Fields {
    op: u8,
    a: usize,
    b: usize,
    c: usize,
    bx: usize,
    sbx: isize,
}

fn decode(ins: u32) -> Fields {
    let bx = ((ins >> 14) & 0x3_FFFF) as usize;
    Fields {
        op: (ins & 0x3F) as u8,
        a: ((ins >> 6) & 0xFF) as usize,
        b: ((ins >> 23) & 0x1FF) as usize,
        c: ((ins >> 14) & 0x1FF) as usize,
        bx,
        sbx: bx as isize - OFFSET_SBX,
    }
}

fn constant_value(c: &Constant) -> Value {
    match c {
        Constant::Nil => Value::Nil,
        Constant::Bool(v) => Value::Bool(*v),
        Constant::Number(v) => Value::from(*v),
        Constant::Str(Some(s)) => Value::Str(s.clone()),
        Constant::Str(None) => Value::Str(String::new()),
    }
}

fn equal_values(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Nil, Value::Nil) => true,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Number(x), Value::Number(y)) => x == y,
        (Value::Str(x), Value::Str(y)) => x == y,
        (Value::Table(x), Value::Table(y)) => x == y,
        (Value::Native(x), Value::Native(y)) => x == y,
        (Value::Stub, Value::Stub) => true,
        _ => false,
    }
}

fn less_values(a: &Value, b: &Value) -> bool {
    match (a.as_number(), b.as_number()) {
        (Some(x), Some(y)) => x < y,
        _ => match (a, b) {
            (Value::Str(x), Value::Str(y)) => x < y,
            _ => false,
        },
    }
}

pub struct Vm<H: ScriptHost> {
    protos: Vec<Proto>,
    children: Vec<Vec<usize>>,
    closures: Vec<Closure>,
    tables: TableStore,
    env: TableId,
    host: H,
    frames: Vec<Frame>,
    results: Vec<Value>,
    steps: usize,
    executed: HashMap<&'static str, usize>,
    last_failed_call: Option<String>,
    /// Prints every function entry with its defined line range. Research and
    /// `--script-trace` only; off by default.
    trace: bool,
    registry: ScriptRegistry,
    loaded: HashSet<String>,
    root: usize,
}

impl<H: ScriptHost> Vm<H> {
    pub fn new(chunk: &Chunk, host: H) -> Self {
        Self::with_registry(chunk, host, ScriptRegistry::empty())
    }

    pub fn with_registry(chunk: &Chunk, host: H, registry: ScriptRegistry) -> Self {
        let mut vm = Self {
            protos: Vec::new(),
            children: Vec::new(),
            closures: Vec::new(),
            tables: TableStore::new(),
            env: TableId(0),
            host,
            frames: Vec::new(),
            results: Vec::new(),
            steps: STEP_BUDGET,
            executed: HashMap::new(),
            last_failed_call: None,
            trace: false,
            registry,
            loaded: HashSet::new(),
            root: 0,
        };
        vm.tables.insert(Table::new(true)); // _ENV, id 0
        vm.root = vm.add_chunk(chunk);
        vm
    }

    fn add_chunk(&mut self, chunk: &Chunk) -> usize {
        self.add_proto(&chunk.root)
    }

    fn add_proto(&mut self, proto: &Proto) -> usize {
        let index = self.protos.len();
        self.protos.push(proto.clone());
        self.children.push(Vec::new());
        let mut kids = Vec::with_capacity(proto.protos.len());
        for child in &proto.protos {
            kids.push(self.add_proto(child));
        }
        self.children[index] = kids;
        index
    }

    /// Execute the chunk's root function so its globals are defined.
    pub fn run_root(&mut self) -> Result<(), ScriptError> {
        let root = self.root;
        let upvalues = vec![Arc::new(Mutex::new(Value::Table(self.env))); 1];
        let closure = self.closures.len();
        self.closures.push(Closure {
            proto: root,
            upvalues,
        });
        self.call_value(Value::Function(closure), Vec::new(), 0, Some(0))?;
        self.execute()
    }

    /// Call a global defined by a previously run chunk.
    pub fn call_global(&mut self, name: &str, args: Vec<Value>) -> Result<Vec<Value>, ScriptError> {
        let func = self
            .tables
            .get(self.env)
            .get(&Value::Str(name.to_owned()))
            .unwrap_or_else(|| Value::Native(NativeFn::Name(name.to_owned())));
        self.call_value(func, args, 0, Some(1))?;
        self.execute()?;
        Ok(std::mem::take(&mut self.results))
    }

    pub fn set_trace(&mut self, trace: bool) {
        self.trace = trace;
    }

    /// Reads a global from `_ENV`, for client-side state the scripts keep in
    /// tables (`DataContainer[handle]` in the tutorial).
    pub fn global(&self, name: &str) -> Option<Value> {
        self.tables
            .get(self.env)
            .get(&Value::Str(name.to_owned()))
    }

    /// Sets `global[key][field] = value`. Returns false when either table is
    /// missing, so the caller can report the gap instead of guessing.
    pub fn set_global_field(
        &mut self,
        name: &str,
        key: &Value,
        field: &str,
        value: Value,
    ) -> bool {
        let Some(Value::Table(global)) = self.global(name) else {
            return false;
        };
        let Some(Value::Table(state)) = self.tables.get(global).get(key) else {
            return false;
        };
        self.tables
            .get_mut(state)
            .set(Value::Str(field.to_owned()), value)
            .is_ok()
    }

    pub fn host(&self) -> &H {
        &self.host
    }

    pub fn host_mut(&mut self) -> &mut H {
        &mut self.host
    }

    pub fn executed(&self) -> &HashMap<&'static str, usize> {
        &self.executed
    }

    pub fn last_failed_call(&self) -> Option<&str> {
        self.last_failed_call.as_deref()
    }

    /// Names actually defined by the chunks (not stub answers).
    pub fn defined_globals(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .tables
            .get(self.env)
            .map
            .keys()
            .filter_map(|key| match key {
                Value::Str(name) => Some(name.clone()),
                _ => None,
            })
            .collect();
        names.sort();
        names
    }

    /// Globals that are actually callable, excluding data tables.
    pub fn callable_globals(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .tables
            .get(self.env)
            .map
            .iter()
            .filter_map(|(key, value)| match (key, value) {
                (Value::Str(name), Value::Function(_) | Value::Native(_)) => {
                    Some(name.clone())
                }
                _ => None,
            })
            .collect();
        names.sort();
        names
    }

    fn reg(&self, fi: usize, slot: usize) -> Value {
        self.frames[fi]
            .regs
            .get(slot)
            .cloned()
            .unwrap_or(Value::Nil)
    }

    fn set_reg(&mut self, fi: usize, slot: usize, value: Value) {
        let frame = &mut self.frames[fi];
        if slot >= frame.regs.len() {
            frame.regs.resize(slot + 1, Value::Nil);
        }
        frame.regs[slot] = value;
        frame.top = frame.top.max(slot + 1);
    }

    fn constant(&self, fi: usize, index: usize) -> Value {
        let proto = &self.protos[self.closures[self.frames[fi].func].proto];
        proto
            .constants
            .get(index)
            .map(constant_value)
            .unwrap_or(Value::Nil)
    }

    fn rk(&self, fi: usize, field: usize) -> Value {
        if field & BITRK != 0 {
            self.constant(fi, field & (BITRK - 1))
        } else {
            self.reg(fi, field)
        }
    }

    fn code(&self, fi: usize) -> &[u32] {
        &self.protos[self.closures[self.frames[fi].func].proto].code
    }

    fn jump(&mut self, fi: usize, offset: isize) -> Result<(), ScriptError> {
        let next = self.frames[fi].pc as isize + offset;
        if next < 0 || next > self.code(fi).len() as isize {
            return Err(ScriptError::BadPc);
        }
        self.frames[fi].pc = next as usize;
        Ok(())
    }

    fn upvalue(&self, fi: usize, index: usize) -> Cell {
        self.frames[fi]
            .upvalues
            .get(index)
            .cloned()
            .unwrap_or_else(|| Arc::new(Mutex::new(Value::Nil)))
    }

    fn gettable(&mut self, table: Value, key: Value) -> Value {
        match table {
            Value::Table(id) => self
                .tables
                .get(id)
                .get(&key)
                .unwrap_or(Value::Nil),
            Value::Stub => Value::Stub,
            _ => Value::Stub, // S1 permissive: stub host values are indexable
        }
    }

    fn settable(&mut self, table: Value, key: Value, value: Value) {
        if let Value::Table(id) = table {
            let _ = self.tables.get_mut(id).set(key, value);
        }
    }

    fn invoke_native(
        &mut self,
        name: &str,
        args: Vec<Value>,
        retbase: usize,
        nresults: Option<usize>,
    ) -> Result<(), ScriptError> {
        match name {
            "require" | "math" | "os" => {
                if name == "require" {
                    let module = match args.first() {
                        Some(Value::Str(s)) => s.clone(),
                        _ => return Err(ScriptError::MissingModule(name.to_owned())),
                    };
                    return self.require_module(&module, retbase, nresults);
                }
                // S1 builtin placeholder; S2 keeps it until the math/os tables
                // are authored links in the registry.
                let id = self.tables.insert(Table::new(true));
                self.write_results(retbase, vec![Value::Table(id)], nresults, None);
                return Ok(());
            }
            _ => match EngineFn::from_name(name) {
                Some(function) => {
                    let call = EngineCall::new(function, args);
                    let results = self.host.call(call)?;
                    self.write_results(retbase, results, nresults, None);
                    Ok(())
                }
                None if name.starts_with('c') => {
                    Err(ScriptError::UnknownHostCall(name.to_owned()))
                }
                None if self.registry.is_empty() => {
                    // S1 compatibility for tests without a registry.
                    self.write_results(retbase, vec![Value::from(0.0)], nresults, None);
                    Ok(())
                }
                None => Err(ScriptError::UnknownHostCall(name.to_owned())),
            },
        }
    }

    fn require_module(
        &mut self,
        module: &str,
        retbase: usize,
        nresults: Option<usize>,
    ) -> Result<(), ScriptError> {
        if !self.loaded.insert(module.to_owned()) {
            self.write_results(retbase, vec![Value::Bool(true)], nresults, None);
            return Ok(());
        }
        let Some(chunk) = self.registry.get(module).cloned() else {
            if self.registry.is_empty() {
                // S1 compatibility: no registry means stub tables.
                let id = self.tables.insert(Table::new(true));
                self.write_results(retbase, vec![Value::Table(id)], nresults, None);
                return Ok(());
            }
            return Err(ScriptError::MissingModule(module.to_owned()));
        };
        let root = self.add_chunk(&chunk);
        let upvalues = vec![Arc::new(Mutex::new(Value::Table(self.env)))];
        let closure = self.closures.len();
        self.closures.push(Closure {
            proto: root,
            upvalues,
        });
        let size = usize::from(self.protos[root].maxstacksize.max(1));
        self.write_results(retbase, vec![Value::Bool(true)], nresults, None);
        self.frames.push(Frame {
            func: closure,
            pc: 0,
            regs: vec![Value::Nil; size],
            upvalues: vec![Arc::new(Mutex::new(Value::Table(self.env)))],
            varargs: Vec::new(),
            top: size,
            retbase: 0,
            nresults: Some(0),
        });
        Ok(())
    }

    fn call_value(
        &mut self,
        func: Value,
        args: Vec<Value>,
        retbase: usize,
        nresults: Option<usize>,
    ) -> Result<(), ScriptError> {
        match func {
            Value::Function(id) => {
                let closure = self.closures.get(id).cloned().ok_or(ScriptError::CallNonFunction)?;
                if self.trace {
                    let proto = &self.protos[closure.proto];
                    eprintln!(
                        "vm call proto {} lines {}-{} params {}",
                        closure.proto, proto.linedefined, proto.lastlinedefined, proto.numparams
                    );
                }
                let proto = &self.protos[closure.proto];
                let mut regs = vec![Value::Nil; usize::from(proto.maxstacksize.max(1))];
                for (slot, value) in args.iter().take(proto.numparams as usize).enumerate() {
                    regs[slot] = value.clone();
                }
                let varargs = if proto.is_vararg && args.len() > proto.numparams as usize {
                    args[proto.numparams as usize..].to_vec()
                } else {
                    Vec::new()
                };
                let top = regs.len();
                self.frames.push(Frame {
                    func: id,
                    pc: 0,
                    regs,
                    upvalues: closure.upvalues,
                    varargs,
                    top,
                    retbase,
                    nresults,
                });
                Ok(())
            }
            Value::Native(NativeFn::Name(name)) => {
                self.invoke_native(&name, args, retbase, nresults)
            }
            Value::Native(NativeFn::Stub) | Value::Stub => {
                self.write_results(retbase, vec![Value::Stub], nresults, None);
                Ok(())
            }
            other => {
                self.last_failed_call = Some(format!("{other:?}"));
                Err(ScriptError::CallNonFunction)
            }
        }
    }

    /// Write results into the caller frame. `callee` is `None` for host calls
    /// made directly from the current frame.
    fn write_results(
        &mut self,
        retbase: usize,
        results: Vec<Value>,
        nresults: Option<usize>,
        callee: Option<usize>,
    ) {
        if callee.is_none() && self.frames.is_empty() {
            self.results = results;
            return;
        }
        // A Lua return has already popped its frame, a native call never
        // pushed one; in both cases the caller is the last remaining frame.
        let _ = callee;
        if self.frames.is_empty() {
            return;
        }
        let caller = self.frames.len() - 1;
        match nresults {
            Some(count) => {
                for i in 0..count {
                    let value = results.get(i).cloned().unwrap_or(Value::Nil);
                    self.set_reg(caller, retbase + i, value);
                }
            }
            None => {
                for (i, value) in results.iter().enumerate() {
                    self.set_reg(caller, retbase + i, value.clone());
                }
                self.frames[caller].top = retbase + results.len();
            }
        }
    }

    fn execute(&mut self) -> Result<(), ScriptError> {
        while !self.frames.is_empty() {
            self.steps = self.steps.saturating_sub(1);
            if self.steps == 0 {
                return Err(ScriptError::StepBudgetExceeded);
            }
            let fi = self.frames.len() - 1;
            if self.frames[fi].pc >= self.code(fi).len() {
                // A chunk may fall off the end without an explicit RETURN.
                let frame = self.frames.pop().expect("current frame");
                if self.frames.is_empty() {
                    self.results = Vec::new();
                    return Ok(());
                }
                self.write_results(frame.retbase, Vec::new(), frame.nresults, Some(fi));
                continue;
            }
            let ins = self.code(fi)[self.frames[fi].pc];
            self.frames[fi].pc += 1;
            let f = decode(ins);
            *self.executed.entry(opcode_name(f.op)).or_default() += 1;

            match f.op {
                OP_MOVE => {
                    let v = self.reg(fi, f.b);
                    self.set_reg(fi, f.a, v);
                }
                OP_LOADK => {
                    let v = self.constant(fi, f.bx);
                    self.set_reg(fi, f.a, v);
                }
                OP_LOADBOOL => {
                    self.set_reg(fi, f.a, Value::Bool(f.b != 0));
                    if f.c != 0 {
                        self.frames[fi].pc += 1;
                    }
                }
                OP_LOADNIL => {
                    for slot in f.a..=f.a + f.b {
                        self.set_reg(fi, slot, Value::Nil);
                    }
                }
                OP_GETUPVAL => {
                    let cell = self.upvalue(fi, f.b);
                    let v = cell.lock().expect("upvalue lock").clone();
                    self.set_reg(fi, f.a, v);
                }
                OP_GETTABUP => {
                    let cell = self.upvalue(fi, f.b);
                    let table = cell.lock().expect("upvalue lock").clone();
                    let key = self.rk(fi, f.c);
                    let v = self.gettable(table, key);
                    self.set_reg(fi, f.a, v);
                }
                OP_GETTABLE => {
                    let table = self.reg(fi, f.b);
                    let key = self.rk(fi, f.c);
                    let v = self.gettable(table, key);
                    self.set_reg(fi, f.a, v);
                }
                OP_SETTABUP => {
                    let cell = self.upvalue(fi, f.a);
                    let old = cell.lock().expect("upvalue lock").clone();
                    let key = self.rk(fi, f.b);
                    let value = self.rk(fi, f.c);
                    let new = match old {
                        Value::Table(_) => old,
                        _ => Value::Table(self.env),
                    };
                    self.settable(new, key, value);
                }
                OP_SETTABLE => {
                    let table = self.reg(fi, f.a);
                    let key = self.rk(fi, f.b);
                    let value = self.rk(fi, f.c);
                    self.settable(table, key, value);
                }
                OP_NEWTABLE => {
                    let id = self.tables.insert(Table::new(false));
                    self.set_reg(fi, f.a, Value::Table(id));
                }
                OP_ADD | OP_SUB => {
                    let left = self.rk(fi, f.b).as_number().unwrap_or(0.0);
                    let right = self.rk(fi, f.c).as_number().unwrap_or(0.0);
                    let value = if f.op == OP_ADD { left + right } else { left - right };
                    self.set_reg(fi, f.a, Value::from(value));
                }
                OP_LEN => {
                    let value = match self.reg(fi, f.b) {
                        Value::Table(id) => Value::from(self.tables.get(id).len()),
                        Value::Str(s) => Value::from(s.len() as f64),
                        _ => Value::from(0.0),
                    };
                    self.set_reg(fi, f.a, value);
                }
                OP_JMP => self.jump(fi, f.sbx)?,
                OP_EQ | OP_LT => {
                    let left = self.rk(fi, f.b);
                    let right = self.rk(fi, f.c);
                    let result = if f.op == OP_EQ {
                        equal_values(&left, &right)
                    } else {
                        less_values(&left, &right)
                    };
                    let next_ins = *self.code(fi)
                        .get(self.frames[fi].pc)
                        .ok_or(ScriptError::BadPc)?;
                    let next = decode(next_ins);
                    if next.op != OP_JMP {
                        return Err(ScriptError::BadPc);
                    }
                    // Lua pairs the comparison with a JMP. Taken, it skips the
                    // body; not taken, the JMP itself is skipped. Executing it
                    // unconditionally inverts every `if` in the script.
                    if result == (f.a != 0) {
                        self.jump(fi, 1 + next.sbx)?;
                    } else {
                        self.jump(fi, 1)?;
                    }
                }
                OP_CALL => {
                    let func = self.reg(fi, f.a);
                    let stop = if f.b == 0 {
                        self.frames[fi].top
                    } else {
                        f.a + f.b
                    };
                    let args: Vec<Value> = (f.a + 1..stop).map(|slot| self.reg(fi, slot)).collect();
                    let nresults = if f.c == 0 { None } else { Some(f.c - 1) };
                    if self.trace {
                        eprintln!("vm call {func:?} args={args:?}");
                    }
                    self.call_value(func, args, f.a, nresults)?;
                }
                OP_RETURN => {
                    let stop = if f.b == 0 {
                        self.frames[fi].top
                    } else {
                        f.a + f.b - 1
                    };
                    let results: Vec<Value> = (f.a..stop).map(|slot| self.reg(fi, slot)).collect();
                    let frame = self.frames.pop().expect("current frame");
                    if self.frames.is_empty() {
                        self.results = results;
                        return Ok(());
                    }
                    let retbase = frame.retbase;
                    let nresults = frame.nresults;
                    self.write_results(retbase, results, nresults, Some(fi));
                }
                OP_FORPREP => {
                    for slot in f.a..f.a + 3 {
                        let raw = self.reg(fi, slot);
                        let value = match raw.as_number() {
                            Some(v) => v,
                            None => {
                                self.last_failed_call = Some(format!(
                                    "FORPREP {:?} at slots {}-{}",
                                    (f.a..f.a + 3).map(|s| self.reg(fi, s)).collect::<Vec<_>>(),
                                    f.a,
                                    f.a + 2
                                ));
                                return Err(ScriptError::BadForValue);
                            }
                        };
                        self.set_reg(fi, slot, Value::from(value));
                    }
                    let step = self.reg(fi, f.a + 2).as_number().unwrap_or(0.0);
                    let init = self.reg(fi, f.a).as_number().unwrap_or(0.0);
                    self.set_reg(fi, f.a, Value::from(init - step));
                    self.jump(fi, f.sbx)?;
                }
                OP_FORLOOP => {
                    let init = self.reg(fi, f.a).as_number().unwrap_or(0.0);
                    let limit = self.reg(fi, f.a + 1).as_number().unwrap_or(0.0);
                    let step = self.reg(fi, f.a + 2).as_number().unwrap_or(0.0);
                    let next = init + step;
                    let keep = if step > 0.0 { next <= limit } else { next >= limit };
                    if keep {
                        self.set_reg(fi, f.a, Value::from(next));
                        self.set_reg(fi, f.a + 3, Value::from(next));
                        self.jump(fi, f.sbx)?;
                    }
                }
                OP_SETLIST => {
                    let table = self.reg(fi, f.a);
                    let n = if f.b == 0 {
                        self.frames[fi].top.saturating_sub(f.a + 1)
                    } else {
                        f.b
                    };
                    let last = (f.c - 1) * LFIELDS_PER_FLUSH + n;
                    for i in 1..=n {
                        let value = self.reg(fi, f.a + i);
                        self.settable(table.clone(), Value::from((last - n + i) as f64), value);
                    }
                    self.frames[fi].top = self.frames[fi].regs.len();
                }
                OP_CLOSURE => {
                    let local_child = f.bx;
                    let parent_proto = self.closures[self.frames[fi].func].proto;
                    let global = self.children[parent_proto]
                        .get(local_child)
                        .copied()
                        .ok_or(ScriptError::MissingChild(local_child))?;
                    let mut upvalues = Vec::new();
                    let proto_upvalues = self.protos[global].upvalues.clone();
                    for uv in proto_upvalues {
                        let value = if uv.instack != 0 {
                            self.reg(fi, uv.idx as usize)
                        } else {
                            self.upvalue(fi, uv.idx as usize).lock().expect("upvalue lock").clone()
                        };
                        upvalues.push(Arc::new(Mutex::new(value)));
                    }
                    let id = self.closures.len();
                    self.closures.push(Closure {
                        proto: global,
                        upvalues,
                    });
                    self.set_reg(fi, f.a, Value::Function(id));
                }
                OP_VARARG => {
                    let count = f.b.saturating_sub(1);
                    let varargs = self.frames[fi].varargs.clone();
                    for i in 0..count {
                        let value = varargs.get(i).cloned().unwrap_or(Value::Nil);
                        self.set_reg(fi, f.a + i, value);
                    }
                }
                other => return Err(ScriptError::UnknownOpcode(other)),
            }
        }
        Ok(())
    }
}
