//! Pure, read-only Lua 5.2.2 support for the clean-room port.
//!
//! S0 of `docs/tasks/script/Done/F4-script-bridge.md`: parse the shipped `.script` chunks
//! into typed data. Later slices add the value model, VM and host bridge here.

mod chunk;
mod host;
mod registry;
mod value;
mod vm;

pub use chunk::{
    Chunk, Constant, Local, Proto, ScriptError, UpvalueDesc, OPCODE_NAMES, opcode_name,
    parse_chunk,
};
pub use host::{EngineCall, EngineFn, RecordingHost, ScriptHost};
pub use registry::ScriptRegistry;
pub use value::{NativeFn, Number, Table, TableId, TableStore, Value};
pub use vm::Vm;

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};

    fn collect_scripts(path: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(path).expect("script dir readable") {
            let path = entry.expect("script dir entry").path();
            if path.is_dir() {
                collect_scripts(&path, out);
            } else if path.extension().is_some_and(|ext| ext == "script") {
                out.push(path);
            }
        }
    }

    /// A minimal but structurally complete Lua 5.2.2 chunk, built here rather
    /// than copied from any game file.
    fn minimal_chunk() -> Vec<u8> {
        let mut b = Vec::new();
        b.extend_from_slice(b"\x1bLua");
        b.extend_from_slice(&[
            0x52, // version 5.2
            0x00, // official format
            0x01, // little endian
            0x04, // sizeof(int)
            0x04, // sizeof(size_t)
            0x04, // sizeof(Instruction)
            0x08, // sizeof(lua_Number)
            0x00, // lua_Number is not integral
        ]);
        b.extend_from_slice(b"\x19\x93\r\n\x1a\n");
        // Root function: linedefined=0, lastlinedefined=0, 0 params, vararg,
        // stack=2, one instruction, no constants/protos, one upvalue (_ENV).
        b.extend_from_slice(&0i32.to_le_bytes());
        b.extend_from_slice(&0i32.to_le_bytes());
        b.extend_from_slice(&[0, 1, 2]);
        b.extend_from_slice(&1i32.to_le_bytes()); // code length
        b.extend_from_slice(&0u32.to_le_bytes()); // one MOVE instruction
        b.extend_from_slice(&0i32.to_le_bytes()); // constants
        b.extend_from_slice(&0i32.to_le_bytes()); // protos
        b.extend_from_slice(&1i32.to_le_bytes()); // upvalues
        b.extend_from_slice(&[1, 0]);
        b.extend_from_slice(&0u32.to_le_bytes()); // source == NULL
        b.extend_from_slice(&0i32.to_le_bytes()); // lineinfo
        b.extend_from_slice(&0i32.to_le_bytes()); // locals
        b.extend_from_slice(&0i32.to_le_bytes()); // upvalue names
        b
    }

    #[test]
    fn parses_a_minimal_52_chunk() {
        let bytes = minimal_chunk();
        assert_eq!(bytes.len(), 67);
        let chunk = parse_chunk(&bytes).expect("minimal chunk must parse");
        assert!(chunk.root.is_vararg);
        assert_eq!(chunk.root.maxstacksize, 2);
        assert_eq!(chunk.root.code, vec![0]);
        assert_eq!(chunk.root.upvalues.len(), 1);
        assert_eq!(chunk.functions().count(), 1);
    }

    #[test]
    fn rejects_bad_headers_and_truncated_chunks() {
        let mut bytes = minimal_chunk();
        bytes[0] = 0;
        assert_eq!(parse_chunk(&bytes), Err(ScriptError::BadSignature));

        let mut bytes = minimal_chunk();
        bytes[4] = 0x51;
        assert_eq!(parse_chunk(&bytes), Err(ScriptError::BadVersion(0x51)));

        let mut bytes = minimal_chunk();
        bytes[12] = 0;
        assert_eq!(parse_chunk(&bytes), Err(ScriptError::BadTail));

        assert_eq!(
            parse_chunk(&minimal_chunk()[..40]),
            Err(ScriptError::Truncated)
        );
    }

    #[test]
    fn rejects_implausible_counts_without_allocating() {
        let mut bytes = minimal_chunk();
        // ncode lives at offset 29 (18-byte header + two i32 + three bytes).
        bytes[29..33].copy_from_slice(&i32::MAX.to_le_bytes());
        assert_eq!(parse_chunk(&bytes), Err(ScriptError::Truncated));
    }

    /// Real scripts are never committed here. Point this test at the user's
    /// installation; it skips when the variable is unset so the gate stays
    /// portable.
    fn installed_script_dir() -> Option<PathBuf> {
        let value = std::env::var("FIESTA_LUA_SCRIPT_DIR").ok()?;
        let path = PathBuf::from(value);
        path.is_dir().then_some(path)
    }

    #[test]
    fn parses_all_installed_scripts_and_matches_measured_histogram() {
        let Some(dir) = installed_script_dir() else {
            eprintln!("FIESTA_LUA_SCRIPT_DIR unset: skipping installed-script test");
            return;
        };

        let mut files = Vec::new();
        collect_scripts(&dir, &mut files);
        files.sort();
        assert_eq!(files.len(), 7, "expected the seven shipped .script files");

        let mut functions = 0usize;
        let mut instructions = 0usize;
        let mut strings = 0usize;
        let mut numbers = 0usize;
        let mut bools = 0usize;
        let mut nils = 0usize;
        let mut histogram: BTreeMap<&'static str, usize> = BTreeMap::new();

        for file in files {
            let bytes = std::fs::read(&file).expect("script file readable");
            let chunk = parse_chunk(&bytes).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
            for proto in chunk.functions() {
                functions += 1;
                instructions += proto.code.len();
                for constant in &proto.constants {
                    match constant {
                        Constant::Nil => nils += 1,
                        Constant::Bool(_) => bools += 1,
                        Constant::Number(_) => numbers += 1,
                        Constant::Str(_) => strings += 1,
                    }
                }
                for ins in &proto.code {
                    *histogram.entry(opcode_name((ins & 0x3f) as u8)).or_default() += 1;
                }
            }
        }

        assert_eq!(functions, 82);
        assert_eq!(instructions, 3_790);
        assert_eq!(histogram.len(), 21, "opcode set: {histogram:?}");
        assert_eq!((strings, numbers, bools, nils), (1_089, 134, 106, 74));
        assert_eq!(histogram["SETTABLE"], 785);
        assert_eq!(histogram["GETTABLE"], 627);
        assert_eq!(histogram["GETTABUP"], 556);
        assert_eq!(histogram["CALL"], 231);
    }

    #[test]
    fn vm_runs_installed_scripts_with_a_stub_host() {
        let Some(dir) = installed_script_dir() else {
            eprintln!("FIESTA_LUA_SCRIPT_DIR unset: skipping VM test");
            return;
        };
        let mut files = Vec::new();
        collect_scripts(&dir, &mut files);
        files.sort();
        assert_eq!(files.len(), 7);

        let mut executed: BTreeMap<&'static str, usize> = BTreeMap::new();
        let mut host_calls = 0usize;

        for file in files {
            let bytes = std::fs::read(&file).expect("script file readable");
            let chunk = parse_chunk(&bytes).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
            let mut vm = Vm::new(&chunk, RecordingHost::default());
            vm.run_root()
                .unwrap_or_else(|e| panic!("root {}: {e}", file.display()));

            let globals = vm.callable_globals();
            for name in globals {
                vm.call_global(&name, Vec::new()).unwrap_or_else(|e| {
                    panic!(
                        "{} / {}: {e} (callee {:?})",
                        file.display(),
                        name,
                        vm.last_failed_call()
                    )
                });
            }
            for (op, count) in vm.executed() {
                *executed.entry(op).or_default() += count;
            }
            host_calls += vm.host().calls.len();
        }

        // Every executed opcode must be one of the measured 21; an unknown
        // opcode would have returned ScriptError::UnknownOpcode above.
        assert_eq!(executed.len(), 21, "executed opcodes: {executed:?}");
        assert!(host_calls > 0, "stub host should have seen script calls");
    }

    #[test]
    fn engine_fn_surface_covers_all_measured_names() {
        assert_eq!(EngineFn::ALL.len(), 98);
        for (name, function) in EngineFn::ALL {
            assert_eq!(EngineFn::from_name(name), Some(*function));
            assert_eq!(function.as_str(), *name);
        }
        for name in [
            "cGetCameraCtrl",
            "cSetCameraCtrl",
            "cMoveCamera",
            "cResetCamera",
            "cBlinkMainMenu",
            "cSetOpenInvenWin",
            "cStaticDamage_smo",
        ] {
            assert!(EngineFn::from_name(name).is_some(), "missing {name}");
        }
        assert_eq!(EngineFn::from_name("cNotMeasured"), None);
    }

    #[test]
    fn unknown_engine_name_is_a_typed_error() {
        let bytes = minimal_chunk();
        let chunk = parse_chunk(&bytes).expect("minimal chunk");
        let mut vm = Vm::new(&chunk, RecordingHost::default());
        vm.run_root().expect("root runs");
        let error = vm.call_global("cNotMeasured", Vec::new()).unwrap_err();
        assert!(matches!(error, ScriptError::UnknownHostCall(name) if name == "cNotMeasured"));
    }

    #[test]
    fn registry_and_typed_host_run_the_tutorial_scripts() {
        let Ok(value) = std::env::var("FIESTA_CLIENT_DIR") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping registry test");
            return;
        };
        let registry = ScriptRegistry::from_client(value).expect("client root loads all scripts");
        let names = registry.names();
        assert_eq!(names.len(), 7, "script modules: {names:?}");

        let chunk = registry.get("Tutorial").expect("Tutorial module").clone();
        let mut vm = Vm::with_registry(&chunk, RecordingHost::default(), registry);
        vm.run_root().expect("Tutorial root runs");
        for name in vm.callable_globals() {
            vm.call_global(&name, Vec::new())
                .unwrap_or_else(|e| panic!("Tutorial / {name}: {e}"));
        }

        // The tutorial's client contract: create `DataContainer[handle]`, then
        // set the start gate and the step counters the script only reads.
        vm.call_global("Main", vec![Value::from(1.0)])
            .expect("first Main creates the state");
        let key = Value::from(1.0);
        for field in ["InitStep", "MainStep", "SubStep", "UpdateStep"] {
            assert!(
                vm.set_global_field("DataContainer", &key, field, Value::from(1.0)),
                "missing state field {field}"
            );
        }
        vm.call_global("Main", vec![Value::from(1.0)])
            .expect("primed Main runs the first step");

        let calls = &vm.host().calls;
        assert!(!calls.is_empty(), "typed host should have recorded calls");
        let known: Vec<&str> = EngineFn::ALL.iter().map(|(name, _)| *name).collect();
        for call in calls {
            assert!(
                known.contains(&call.function.as_str()),
                "untyped call: {}",
                call.function.as_str()
            );
        }
        // The corpus uses exactly 21 opcodes (static check above). A single
        // primed tutorial tick does not have to reach every one of them; it
        // must only stay inside the measured set.
        assert!(!vm.executed().is_empty());
        for opcode in vm.executed().keys() {
            assert!(
                OPCODE_NAMES.contains(opcode),
                "executed an unknown opcode: {opcode}"
            );
        }
    }
}
