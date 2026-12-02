//! Plain server AI scripts as data (F4/S4b).
//!
//! `9Data/Shine/AIScript` ships four plain Lua files and two precompiled twins.
//! The scripts call a server-side `c*` API that is separate from the client
//! tutorial bridge. This module reads the call surface, keeps unknown names
//! visible, and never executes the scripts.

use std::collections::BTreeSet;
use std::path::Path;

macro_rules! ai_fns {
    ($($name:literal => $variant:ident),* $(,)?) => {
        /// Measured server AI calls. Every name comes from the shipped files.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum AiFn {
            $($variant),*
        }

        impl AiFn {
            pub const ALL: &'static [(&'static str, Self)] = &[
                $(($name, Self::$variant)),*
            ];

            pub fn from_name(name: &str) -> Option<Self> {
                match name {
                    $($name => Some(Self::$variant)),*,
                    _ => None,
                }
            }

            pub fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $name),*
                }
            }
        }
    };
}

ai_fns! {
    "cAIScriptFunc" => CAIScriptFunc,
    "cAIScriptSet" => CAIScriptSet,
    "cAbstateRestTime" => CAbstateRestTime,
    "cAggroList" => CAggroList,
    "cCurSec" => CCurSec,
    "cCurrentSecond" => CCurrentSecond,
    "cDamaged" => CDamaged,
    "cDebugLog" => CDebugLog,
    "cEffectRegen_XY" => CEffectRegenXY,
    "cGetTargetList" => CGetTargetList,
    "cGroupRegen" => CGroupRegen,
    "cIsObjectDead" => CIsObjectDead,
    "cMagicFieldSpread" => CMagicFieldSpread,
    "cMessage" => CMessage,
    "cMobRegen_Obj" => CMobRegenObj,
    "cMobRegen_XY" => CMobRegenXY,
    "cNPCChat" => CNPCChat,
    "cNPCSkillUse" => CNPCSkillUse,
    "cNPCVanish" => CNPCVanish,
    "cObjectHP" => CObjectHP,
    "cObjectLocate" => CObjectLocate,
    "cObjectType" => CObjectType,
    "cRandomInt" => CRandomInt,
    "cRegenGroupActiv" => CRegenGroupActiv,
    "cResetAbstate" => CResetAbstate,
    "cSetAbstate" => CSetAbstate,
    "cSetNPCParam" => CSetNPCParam,
    "cSkillBlast" => CSkillBlast,
    "cTargetHandle" => CTargetHandle,
    "cVanishAll" => CVanishAll,
}

/// One AI script's call surface.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AiScript {
    pub name: String,
    pub calls: BTreeSet<AiFn>,
    /// `c*` names that are not in the measured set. Reported, never dropped.
    pub unknown: BTreeSet<String>,
}

impl AiScript {
    pub fn is_uniform(&self) -> bool {
        self.unknown.is_empty()
    }
}

/// Removes Lua comments and string literals so a name inside a comment or a
/// message cannot be mistaken for a call.
fn strip_lua(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < bytes.len() {
        let byte = bytes[i];
        if byte == b'-' && bytes.get(i + 1) == Some(&b'-') {
            if bytes.get(i + 2) == Some(&b'[') && bytes.get(i + 3) == Some(&b'[') {
                i += 4;
                while i + 1 < bytes.len() && !(bytes[i] == b']' && bytes[i + 1] == b']') {
                    i += 1;
                }
                i = (i + 2).min(bytes.len());
            } else {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
            }
            out.push(' ');
            continue;
        }
        if byte == b'"' || byte == b'\'' {
            let quote = byte;
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' {
                    i += 2;
                    continue;
                }
                if bytes[i] == quote {
                    i += 1;
                    break;
                }
                i += 1;
            }
            out.push(' ');
            continue;
        }
        out.push(byte as char);
        i += 1;
    }
    out
}

/// Reads the `c*` call surface of one AI script.
pub fn parse_ai_script(name: &str, text: &str) -> AiScript {
    let code = strip_lua(text);
    let bytes = code.as_bytes();
    let mut script = AiScript {
        name: name.to_owned(),
        ..Default::default()
    };
    let mut i = 0;
    while i < bytes.len() {
        let start_ok = i == 0 || !is_ident(bytes[i - 1]);
        if bytes[i] == b'c' && start_ok {
            let mut end = i + 1;
            while end < bytes.len() && is_ident(bytes[end]) {
                end += 1;
            }
            let mut call_at = end;
            while call_at < bytes.len() && bytes[call_at].is_ascii_whitespace() {
                call_at += 1;
            }
            if call_at < bytes.len() && bytes[call_at] == b'(' {
                let name = &code[i..end];
                match AiFn::from_name(name) {
                    Some(function) => {
                        script.calls.insert(function);
                    }
                    None => {
                        script.unknown.insert(name.to_owned());
                    }
                }
            }
            i = end;
            continue;
        }
        i += 1;
    }
    script
}

fn is_ident(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// Loads every plain `.lua` AI script in a directory, sorted by name.
pub fn load_ai_scripts(dir: &Path) -> std::io::Result<Vec<AiScript>> {
    let mut paths: Vec<_> = std::fs::read_dir(dir)?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "lua"))
        .collect();
    paths.sort();
    let mut scripts = Vec::with_capacity(paths.len());
    for path in paths {
        let text = std::fs::read(&path)?;
        let text = String::from_utf8_lossy(&text);
        let name = path
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default();
        scripts.push(parse_ai_script(&name, &text));
    }
    Ok(scripts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comments_and_strings_do_not_count_as_calls() {
        let text = r#"
            -- cFakeCall(1)
            --[[ cAlsoFake(2) ]]
            local message = "cNotACall(3)"
            cAIScriptSet(1)
            cMessage(message)
        "#;
        let script = parse_ai_script("probe", text);
        assert_eq!(
            script.calls,
            BTreeSet::from([AiFn::CAIScriptSet, AiFn::CMessage])
        );
        assert!(script.unknown.is_empty());
    }

    #[test]
    fn unknown_calls_stay_visible() {
        let script = parse_ai_script("probe", "cFutureThing(1)");
        assert!(script.calls.is_empty());
        assert_eq!(script.unknown, BTreeSet::from(["cFutureThing".to_owned()]));
        assert!(!script.is_uniform());
    }

    #[test]
    fn installed_ai_scripts_cover_the_measured_set() {
        let Ok(root) = std::env::var("FIESTA_SERVER_DIR") else {
            eprintln!("FIESTA_SERVER_DIR unset: skipping AI script test");
            return;
        };
        let dir = Path::new(&root).join("9Data/Shine/AIScript");
        let scripts = load_ai_scripts(&dir).expect("AI script directory");
        assert!(!scripts.is_empty(), "no plain AI scripts found");
        let mut union = BTreeSet::new();
        for script in &scripts {
            assert!(
                script.is_uniform(),
                "{} has unmeasured calls: {:?}",
                script.name,
                script.unknown
            );
            union.extend(script.calls.iter().copied());
        }
        assert_eq!(union.len(), AiFn::ALL.len(), "measured AI set drifted");
    }

    /// Compiled twins under `9Data/Shine/AIScript/*.luac` are Lua **5.1**
    /// chunks (version byte `0x51`), while the client bridge reads 5.2.2.
    /// They stay out of the data path until a 5.1 reader exists; the plain
    /// `.lua` files are the source of truth for this slice.
    #[test]
    fn compiled_twins_are_lua_51() {
        let Ok(root) = std::env::var("FIESTA_SERVER_DIR") else {
            eprintln!("FIESTA_SERVER_DIR unset: skipping AI version test");
            return;
        };
        let dir = Path::new(&root).join("9Data/Shine/AIScript");
        let binary = std::fs::read(dir.join("BH_Humar.luac")).expect("compiled script");
        assert_eq!(binary.get(..4), Some(&b"\x1bLua"[..]));
        assert_eq!(
            binary.get(4),
            Some(&0x51),
            "server AI chunks are Lua 5.1, not 5.2"
        );
        assert!(matches!(
            fiesta_script::parse_chunk(&binary),
            Err(fiesta_script::ScriptError::BadVersion(0x51))
        ));
    }
}
