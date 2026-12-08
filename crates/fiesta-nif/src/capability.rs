//! Per-NIF capability report.
//!
//! The report is built from the serialized block-type table and the coverage
//! manifest ([`crate::manifest`]). It is header-driven on purpose: an
//! unknown block body stops the parser, but the header still names every
//! block type, so the report can classify the file instead of panicking.
//!
//! Dispatch is by block type only. There is no block-index, asset-path or
//! node-name branch here or in the consumers.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::documented_fields;
use crate::header::NifHeader;
use crate::manifest::{self, Stage};

/// Coverage of one serialized block type in the running runtime.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CapabilityStatus {
    /// Every authored field reaches an observable effect.
    Full,
    /// Some fields are interpreted, some are a named gap.
    Partial,
    /// No runtime consumer; a typed gap.
    None,
    /// The parser knows the type name but the runtime has no manifest entry.
    Unknown,
}

impl CapabilityStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Partial => "partial",
            Self::None => "none",
            Self::Unknown => "unknown",
        }
    }
}

/// One block type in a capability report.
#[derive(Clone, Debug)]
pub struct TypeCapability {
    pub name: String,
    /// Header instances in the reported NIF.
    pub count: usize,
    pub status: CapabilityStatus,
    /// Stable gap description from the manifest.
    pub reason: &'static str,
    /// Parser fields that are decoded but not interpreted, when known.
    pub missing: Vec<&'static str>,
}

/// Totals of a capability report.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CapabilityTotals {
    pub full: usize,
    pub partial: usize,
    pub none: usize,
    pub unknown: usize,
}

/// Capability report for one NIF.
#[derive(Clone, Debug, Default)]
pub struct CapabilityReport {
    pub path: String,
    pub version: String,
    pub types: Vec<TypeCapability>,
    pub totals: CapabilityTotals,
}

/// Types that may stay `None` without failing the coverage gate.
///
/// Every entry names the owning task. An unlisted `None` or `Unknown` type
/// fails the gate; the list is the documented exception table.
pub const NONE_EXCEPTIONS: &[(&str, &str)] = &[
    (
        "NiSkinPartition",
        "NIF-P9.6: partition vertices/weights are not consumed yet",
    ),
];

pub fn none_exception(name: &str) -> Option<&'static str> {
    NONE_EXCEPTIONS
        .iter()
        .find(|(type_name, _)| *type_name == name)
        .map(|(_, reason)| *reason)
}

fn status_for(spec: &manifest::Spec) -> CapabilityStatus {
    // Runtime capability is the observable `apply` stage. `eval` says the
    // data is interpreted, but a type without an applied effect is a gap.
    match spec.apply {
        Stage::Full => CapabilityStatus::Full,
        Stage::Partial => CapabilityStatus::Partial,
        Stage::None | Stage::Input => CapabilityStatus::None,
    }
}

/// Status of one type name, or `None` when the type is not in the manifest.
///
/// The corpus gate uses this function so it cannot drift from the per-NIF
/// report; there is no second status table.
pub fn status_of(name: &str) -> Option<CapabilityStatus> {
    manifest::spec(name).map(|spec| status_for(&spec))
}

impl CapabilityReport {
    /// Builds the report from the header block table.
    pub fn from_header(header: &NifHeader, path: impl Into<String>) -> Self {
        let mut types = Vec::new();
        for (name, count) in header.type_histogram() {
            let (status, reason) = match manifest::spec(name) {
                Some(spec) => (status_for(&spec), spec.note),
                None => (
                    CapabilityStatus::Unknown,
                    "not in the runtime manifest; typed gap, not a panic",
                ),
            };
            let missing = if status == CapabilityStatus::Full {
                Vec::new()
            } else {
                documented_fields(name, header.legacy, header.legacy_101).to_vec()
            };
            types.push(TypeCapability {
                name: name.to_string(),
                count,
                status,
                reason,
                missing,
            });
        }
        // Stable order: gaps first, then name.
        types.sort_by(|a, b| {
            b.status
                .cmp(&a.status)
                .then_with(|| a.name.cmp(&b.name))
        });
        let mut totals = CapabilityTotals::default();
        for ty in &types {
            match ty.status {
                CapabilityStatus::Full => totals.full += 1,
                CapabilityStatus::Partial => totals.partial += 1,
                CapabilityStatus::None => totals.none += 1,
                CapabilityStatus::Unknown => totals.unknown += 1,
            }
        }
        Self {
            path: path.into(),
            version: header.version_text(),
            types,
            totals,
        }
    }

    /// Parses only the header, so an unknown block body still yields a report.
    pub fn from_bytes(data: &[u8], path: impl Into<String>) -> Result<Self, crate::NifError> {
        let header = crate::header::parse_header(data)?;
        Ok(Self::from_header(&header, path))
    }

    /// Types that must fail the gate: unlisted `None` or any `Unknown`.
    pub fn blocking(&self) -> Vec<&TypeCapability> {
        self.types
            .iter()
            .filter(|ty| match ty.status {
                CapabilityStatus::Unknown => true,
                CapabilityStatus::None => none_exception(&ty.name).is_none(),
                _ => false,
            })
            .collect()
    }

    /// One-line-per-type text for `nifdump --capability`.
    pub fn format_text(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(
            out,
            "capability {} version {} types {} full {} partial {} none {} unknown {}",
            self.path,
            self.version,
            self.types.len(),
            self.totals.full,
            self.totals.partial,
            self.totals.none,
            self.totals.unknown
        );
        for ty in &self.types {
            let exception = none_exception(&ty.name);
            let _ = write!(
                out,
                "  {:<40} x{:<7} {:<8}",
                ty.name,
                ty.count,
                ty.status.as_str()
            );
            if let Some(reason) = exception {
                let _ = write!(out, " exception: {reason}");
            } else if !ty.reason.is_empty() {
                let _ = write!(out, " {}", ty.reason);
            }
            if !ty.missing.is_empty() {
                let _ = write!(out, " [fields: {}]", ty.missing.join(", "));
            }
            out.push('\n');
        }
        out
    }

    /// Aggregate over several reports, used by the corpus gate.
    pub fn merge(path: impl Into<String>, reports: &[CapabilityReport]) -> Self {
        let mut by_type: BTreeMap<&str, (usize, CapabilityStatus, &'static str, Vec<&'static str>)> =
            BTreeMap::new();
        for report in reports {
            for ty in &report.types {
                let entry = by_type.entry(ty.name.as_str()).or_insert((
                    0,
                    ty.status,
                    ty.reason,
                    ty.missing.clone(),
                ));
                entry.0 += ty.count;
            }
        }
        let mut types: Vec<TypeCapability> = by_type
            .into_iter()
            .map(|(name, (count, status, reason, missing))| TypeCapability {
                name: name.to_string(),
                count,
                status,
                reason,
                missing,
            })
            .collect();
        types.sort_by(|a, b| b.status.cmp(&a.status).then_with(|| a.name.cmp(&b.name)));
        let mut totals = CapabilityTotals::default();
        for ty in &types {
            match ty.status {
                CapabilityStatus::Full => totals.full += 1,
                CapabilityStatus::Partial => totals.partial += 1,
                CapabilityStatus::None => totals.none += 1,
                CapabilityStatus::Unknown => totals.unknown += 1,
            }
        }
        Self {
            path: path.into(),
            version: String::new(),
            types,
            totals,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Minimal 20.0.0.4 NIF header with one block per type name. The body is
    /// omitted on purpose: the capability report is header-driven and must
    /// classify an unknown body instead of failing.
    fn nif_bytes(types: &[&str]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"Gamebryo File Format, Version 20.0.0.4\n");
        out.extend_from_slice(&crate::header::VERSION_20_0_0_4.to_le_bytes());
        out.push(1); // little endian
        out.extend_from_slice(&0u32.to_le_bytes()); // user version
        out.extend_from_slice(&(types.len() as u32).to_le_bytes());
        out.extend_from_slice(&(types.len() as u16).to_le_bytes());
        for ty in types {
            out.extend_from_slice(&(ty.len() as u32).to_le_bytes());
            out.extend_from_slice(ty.as_bytes());
        }
        for index in 0..types.len() {
            out.extend_from_slice(&(index as u16).to_le_bytes());
        }
        out.extend_from_slice(&0u32.to_le_bytes()); // group count
        out
    }

    #[test]
    fn report_classifies_full_partial_none_and_unknown() {
        let data = nif_bytes(&[
            "NiNode",
            "NiTexturingProperty",
            "NiSkinPartition",
            "MadeUpBlock",
        ]);
        let report = CapabilityReport::from_bytes(&data, "synthetic.nif")
            .expect("header-only synthetic NIF");
        let by = |name: &str| {
            report
                .types
                .iter()
                .find(|ty| ty.name == name)
                .unwrap_or_else(|| panic!("missing {name}"))
        };
        assert_eq!(by("NiNode").status, CapabilityStatus::Full);
        assert_eq!(by("NiTexturingProperty").status, CapabilityStatus::Partial);
        assert_eq!(by("NiSkinPartition").status, CapabilityStatus::None);
        assert_eq!(by("MadeUpBlock").status, CapabilityStatus::Unknown);
        assert_eq!(
            report.totals,
            CapabilityTotals {
                full: 1,
                partial: 1,
                none: 1,
                unknown: 1,
            }
        );
    }

    #[test]
    fn gate_fails_unknown_and_unlisted_none_but_allows_the_exception() {
        let allowed = CapabilityReport::from_bytes(
            &nif_bytes(&["NiNode", "NiSkinPartition"]),
            "allowed.nif",
        )
        .expect("synthetic NIF");
        assert!(allowed.blocking().is_empty(), "skin partition is excepted");

        let blocked = CapabilityReport::from_bytes(&nif_bytes(&["NiNode", "MadeUpBlock"]), "blocked.nif")
            .expect("synthetic NIF");
        let blocking = blocked.blocking();
        assert_eq!(blocking.len(), 1);
        assert_eq!(blocking[0].name, "MadeUpBlock");
    }

    #[test]
    fn report_works_without_a_body_parse() {
        // The synthetic NIF has no block body at all. The header-only report
        // must still classify the unknown type as a typed gap, not a panic.
        let report =
            CapabilityReport::from_bytes(&nif_bytes(&["MadeUpBlock"]), "gap.nif")
                .expect("header-only synthetic NIF");
        assert_eq!(report.totals.unknown, 1);
        assert!(report.format_text().contains("unknown"));
    }
}
