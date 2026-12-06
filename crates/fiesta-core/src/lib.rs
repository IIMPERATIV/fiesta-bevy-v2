//! Foundation types for the Fiesta port (F0 / C2).
//!
//! This crate is layer L0: no Bevy, no filesystem I/O, no format knowledge.
//! Its job is to make accounting explicit. Every file and every NIF block
//! ends up in a typed category, so nothing can disappear silently.

use std::fmt;

/// Stable reason identifiers. The text form is part of the generated report
/// and must not change without updating the reason table in this module.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum ReasonId {
    NifUnsupportedBlock,
    NifUnsupportedVersion,
    NifBrokenBody,
    NifTruncated,
    NifUndocumentedField,
    NifInvalidString,
    NifStringLengthDesync,
    NifDesync,
    ShnTruncated,
    ShnLengthMismatch,
    ShnZeroLength,
    ShnAlternateContainer,
    ShnRowDataShort,
    QuestContainer,
    ShnUnknownType,
    ShnTrailingBytes,
    MapUnknownLine,
    MapUnknownKey,
    MapInvalidNumber,
    AudioUnknownChunk,
    AudioNotRiff,
    McoUninterpretedPayload,
    CorpusMissing,
}

impl ReasonId {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NifUnsupportedBlock => "NIF_UNSUPPORTED_BLOCK",
            Self::NifUnsupportedVersion => "NIF_UNSUPPORTED_VERSION",
            Self::NifBrokenBody => "NIF_BROKEN_BODY",
            Self::NifTruncated => "NIF_TRUNCATED",
            Self::NifUndocumentedField => "NIF_UNDOCUMENTED_FIELD",
            Self::NifInvalidString => "NIF_INVALID_STRING",
            Self::NifStringLengthDesync => "NIF_STRING_LENGTH_DESYNC",
            Self::NifDesync => "NIF_DESYNC",
            Self::ShnTruncated => "SHN_TRUNCATED",
            Self::ShnLengthMismatch => "SHN_LENGTH_MISMATCH",
            Self::ShnZeroLength => "SHN_ZERO_LENGTH",
            Self::ShnAlternateContainer => "SHN_ALTERNATE_CONTAINER",
            Self::ShnRowDataShort => "SHN_ROW_DATA_SHORT",
            Self::QuestContainer => "QUEST_CONTAINER",
            Self::ShnUnknownType => "SHN_UNKNOWN_TYPE",
            Self::ShnTrailingBytes => "SHN_TRAILING_BYTES",
            Self::MapUnknownLine => "MAP_UNKNOWN_LINE",
            Self::MapUnknownKey => "MAP_UNKNOWN_KEY",
            Self::MapInvalidNumber => "MAP_INVALID_NUMBER",
            Self::AudioUnknownChunk => "AUDIO_UNKNOWN_CHUNK",
            Self::AudioNotRiff => "AUDIO_NOT_RIFF",
            Self::McoUninterpretedPayload => "MCO_UNINTERPRETED_PAYLOAD",
            Self::CorpusMissing => "CORPUS_MISSING",
        }
    }
}

impl fmt::Display for ReasonId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Why a value without an authored link is still present. A fallback is an
/// explicit, nameable decision, never a silent default (F2 / D0067).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum FallbackReason {
    NoAuthoredUnit,
    FontIniUnproven,
    BgmVolumeUnit,
    BgmDelayUnit,
    ZoneShapeUnit,
    UiPlacementUnproven,
    UiFitUnproven,
    WeaponFamilyUnproven,
    AssetRootPrecedence,
    VisualSignoffOpen,
    PropColliderHeuristic,
    AudioSemanticsOpen,
    ScriptTransitionDefault,
    TextureLocaleVariant,
    TextureCubeConsumer,
}

impl FallbackReason {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NoAuthoredUnit => "NO_AUTHORED_UNIT",
            Self::FontIniUnproven => "FONT_INI_UNPROVEN",
            Self::BgmVolumeUnit => "BGM_VOLUME_UNIT",
            Self::BgmDelayUnit => "BGM_DELAY_UNIT",
            Self::ZoneShapeUnit => "ZONE_SHAPE_UNIT",
            Self::UiPlacementUnproven => "UI_PLACEMENT_UNPROVEN",
            Self::UiFitUnproven => "UI_FIT_UNPROVEN",
            Self::WeaponFamilyUnproven => "WEAPON_FAMILY_UNPROVEN",
            Self::AssetRootPrecedence => "ASSET_ROOT_PRECEDENCE",
            Self::VisualSignoffOpen => "VISUAL_SIGNOFF_OPEN",
            Self::PropColliderHeuristic => "PROP_COLLIDER_HEURISTIC",
            Self::AudioSemanticsOpen => "AUDIO_SEMANTICS_OPEN",
            Self::ScriptTransitionDefault => "SCRIPT_TRANSITION_DEFAULT",
            Self::TextureLocaleVariant => "TEXTURE_LOCALE_VARIANT",
            Self::TextureCubeConsumer => "TEXTURE_CUBE_CONSUMER",
        }
    }
}

impl fmt::Display for FallbackReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Where one file ended up. `Parsed` means fully understood. A gap or a
/// rejection always carries a reason from the closed list above.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Disposition {
    Parsed,
    ParsedWithGap { reason: ReasonId },
    Rejected { reason: ReasonId },
}

impl Disposition {
    pub fn reason(&self) -> Option<ReasonId> {
        match self {
            Self::Parsed => None,
            Self::ParsedWithGap { reason } | Self::Rejected { reason } => Some(*reason),
        }
    }
}

/// Where one NIF block ended up (D0088).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BlockDisposition {
    Rendered,
    Evaluated,
    Documented { reason: ReasonId },
    AuthoredHidden { reason: ReasonId },
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct BlockCounts {
    pub rendered: usize,
    pub evaluated: usize,
    pub documented: usize,
    pub authored_hidden: usize,
}

impl BlockCounts {
    pub fn total(self) -> usize {
        self.rendered + self.evaluated + self.documented + self.authored_hidden
    }
}

/// Audit of a single NIF file. One entry per block index, no duplicates.
#[derive(Clone, Debug)]
pub struct BlockAudit {
    pub file: String,
    pub block_count: usize,
    /// `(block index, block type name, disposition)`.
    pub entries: Vec<(usize, String, BlockDisposition)>,
    /// Consumed fields that are not interpreted. `usize::MAX` means the
    /// field belongs to the header rather than to a block.
    pub documented_fields: Vec<(usize, String)>,
}

impl BlockAudit {
    pub fn new(file: impl Into<String>, block_count: usize) -> Self {
        Self {
            file: file.into(),
            block_count,
            entries: Vec::with_capacity(block_count),
            documented_fields: Vec::new(),
        }
    }

    pub fn record(
        &mut self,
        index: usize,
        type_name: impl Into<String>,
        disposition: BlockDisposition,
    ) {
        self.entries.push((index, type_name.into(), disposition));
    }

    pub fn record_field(&mut self, block_index: usize, field: impl Into<String>) {
        self.documented_fields.push((block_index, field.into()));
    }

    /// Every block must be accounted exactly once.
    pub fn validate(&self) -> Result<(), AuditError> {
        if self.entries.len() != self.block_count {
            return Err(AuditError::BlockCountMismatch {
                file: self.file.clone(),
                actual: self.entries.len(),
                expected: self.block_count,
            });
        }
        let mut seen = std::collections::HashSet::with_capacity(self.entries.len());
        for (index, _, _) in &self.entries {
            if !seen.insert(*index) {
                return Err(AuditError::DuplicateBlockIndex {
                    file: self.file.clone(),
                    index: *index,
                });
            }
        }
        Ok(())
    }

    pub fn counts(&self) -> BlockCounts {
        let mut counts = BlockCounts::default();
        for (_, _, disposition) in &self.entries {
            match disposition {
                BlockDisposition::Rendered => counts.rendered += 1,
                BlockDisposition::Evaluated => counts.evaluated += 1,
                BlockDisposition::Documented { .. } => counts.documented += 1,
                BlockDisposition::AuthoredHidden { .. } => counts.authored_hidden += 1,
            }
        }
        counts
    }
}

/// Audit of the whole corpus. Each file is classified exactly once.
#[derive(Clone, Debug, Default)]
pub struct FileAudit {
    pub files: Vec<(String, Disposition)>,
    pub blocks: Vec<BlockAudit>,
    /// Format-specific gaps: `(file, where, reason)`. Used by line-based
    /// formats (SHMD/INI) that have no NIF-style block table.
    pub notes: Vec<(String, String, ReasonId)>,
}

impl FileAudit {
    pub fn record_file(&mut self, path: impl Into<String>, disposition: Disposition) {
        self.files.push((path.into(), disposition));
    }

    pub fn record_blocks(&mut self, audit: BlockAudit) {
        self.blocks.push(audit);
    }

    pub fn record_note(
        &mut self,
        file: impl Into<String>,
        where_: impl Into<String>,
        reason: ReasonId,
    ) {
        self.notes.push((file.into(), where_.into(), reason));
    }

    pub fn validate(&self) -> Result<(), AuditError> {
        let mut seen = std::collections::HashSet::with_capacity(self.files.len());
        for (path, _) in &self.files {
            if !seen.insert(path.as_str()) {
                return Err(AuditError::DuplicateFile {
                    file: path.clone(),
                });
            }
        }
        for audit in &self.blocks {
            audit.validate()?;
        }
        Ok(())
    }

    /// Aggregated count of each consumed-but-uninterpreted field name.
    pub fn documented_field_counts(&self) -> std::collections::BTreeMap<String, usize> {
        let mut counts = std::collections::BTreeMap::new();
        for audit in &self.blocks {
            for (_, field) in &audit.documented_fields {
                *counts.entry(field.clone()).or_insert(0) += 1;
            }
        }
        counts
    }

    pub fn to_markdown(&self) -> String {
        let mut out = String::new();
        out.push_str("# Format coverage\n\n");
        out.push_str("Generated by `fiestadump --sweep --all`. Do not edit by hand.\n\n");
        out.push_str("| Files | Count |\n|---|---:|\n");
        out.push_str(&format!("| total | {} |\n", self.files.len()));
        for (label, predicate) in [
            ("parsed", 0),
            ("parsed with gap", 1),
            ("rejected", 2),
        ] {
            let count = self
                .files
                .iter()
                .filter(|(_, d)| match (predicate, d) {
                    (0, Disposition::Parsed) => true,
                    (1, Disposition::ParsedWithGap { .. }) => true,
                    (2, Disposition::Rejected { .. }) => true,
                    _ => false,
                })
                .count();
            out.push_str(&format!("| {label} | {count} |\n"));
        }
        out.push_str("\n## Reasons\n\n| Reason | Count |\n|---|---:|\n");
        let mut reasons: Vec<(&str, usize)> = Vec::new();
        for (_, disposition) in &self.files {
            if let Some(reason) = disposition.reason() {
                if let Some(entry) = reasons.iter_mut().find(|(name, _)| *name == reason.as_str()) {
                    entry.1 += 1;
                } else {
                    reasons.push((reason.as_str(), 1));
                }
            }
        }
        for (_, _, reason) in &self.notes {
            if let Some(entry) = reasons.iter_mut().find(|(name, _)| *name == reason.as_str()) {
                entry.1 += 1;
            } else {
                reasons.push((reason.as_str(), 1));
            }
        }
        for audit in &self.blocks {
            for (_, _, disposition) in &audit.entries {
                let reason = match disposition {
                    BlockDisposition::Documented { reason }
                    | BlockDisposition::AuthoredHidden { reason } => Some(*reason),
                    _ => None,
                };
                if let Some(reason) = reason {
                    if let Some(entry) =
                        reasons.iter_mut().find(|(name, _)| *name == reason.as_str())
                    {
                        entry.1 += 1;
                    } else {
                        reasons.push((reason.as_str(), 1));
                    }
                }
            }
        }
        reasons.sort_by_key(|(name, _)| *name);
        for (reason, count) in reasons {
            out.push_str(&format!("| {reason} | {count} |\n"));
        }
        if !self.notes.is_empty() {
            out.push_str("\n## Format notes\n\n| File | Where | Reason |\n|---|---|---|\n");
            for (file, where_, reason) in &self.notes {
                out.push_str(&format!("| {file} | {where_} | {} |\n", reason.as_str()));
            }
        }
        out.push_str("\n## NIF block audits\n\n| File | Blocks | Rendered | Evaluated | Documented | Authored hidden |\n|---|---:|---:|---:|---:|---:|\n");
        for audit in &self.blocks {
            let c = audit.counts();
            out.push_str(&format!(
                "| {} | {} | {} | {} | {} | {} |\n",
                audit.file, audit.block_count, c.rendered, c.evaluated, c.documented,
                c.authored_hidden
            ));
        }
        out.push_str("\n## Documented fields\n\n| Field | Count |\n|---|---:|\n");
        for (field, count) in self.documented_field_counts() {
            out.push_str(&format!("| {field} | {count} |\n"));
        }
        out
    }

    pub fn to_json(&self) -> String {
        let mut out = String::from("{\"files\":[");
        for (index, (path, disposition)) in self.files.iter().enumerate() {
            if index > 0 {
                out.push(',');
            }
            out.push_str("{\"path\":\"");
            out.push_str(&json_escape(path));
            out.push_str("\",\"disposition\":");
            match disposition {
                Disposition::Parsed => out.push_str("\"Parsed\""),
                Disposition::ParsedWithGap { reason } => {
                    out.push_str("{\"ParsedWithGap\":\"");
                    out.push_str(reason.as_str());
                    out.push_str("\"}");
                }
                Disposition::Rejected { reason } => {
                    out.push_str("{\"Rejected\":\"");
                    out.push_str(reason.as_str());
                    out.push_str("\"}");
                }
            }
            out.push('}');
        }
        out.push_str("],\"notes\":[");
        for (index, (file, where_, reason)) in self.notes.iter().enumerate() {
            if index > 0 {
                out.push(',');
            }
            out.push_str("{\"file\":\"");
            out.push_str(&json_escape(file));
            out.push_str("\",\"where\":\"");
            out.push_str(&json_escape(where_));
            out.push_str("\",\"reason\":\"");
            out.push_str(reason.as_str());
            out.push_str("\"}");
        }
        out.push_str("],\"blocks\":[");
        for (index, audit) in self.blocks.iter().enumerate() {
            if index > 0 {
                out.push(',');
            }
            out.push_str("{\"file\":\"");
            out.push_str(&json_escape(&audit.file));
            out.push_str("\",\"block_count\":");
            out.push_str(&audit.block_count.to_string());
            out.push_str(",\"counts\":{");
            let counts = audit.counts();
            out.push_str(&format!(
                "\"rendered\":{},\"evaluated\":{},\"documented\":{},\"authored_hidden\":{}",
                counts.rendered, counts.evaluated, counts.documented, counts.authored_hidden
            ));
            out.push_str("},\"documented_field_count\":");
            out.push_str(&audit.documented_fields.len().to_string());
            out.push('}');
        }
        out.push_str("],\"documented_fields\":{");
        for (index, (field, count)) in self.documented_field_counts().into_iter().enumerate() {
            if index > 0 {
                out.push(',');
            }
            out.push('"');
            out.push_str(&json_escape(&field));
            out.push_str("\":");
            out.push_str(&count.to_string());
        }
        out.push_str("}}");
        out
    }
}

fn json_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// Source of a numeric value. D0067 becomes visible in the type system:
/// an authored link, a reproducible measurement, or an explicitly marked
/// fallback. F0 only defines the type; F2 applies it to the game code.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ValueSource<T> {
    Authored { value: T, link: &'static str },
    Measured { value: T, evidence: &'static str },
    Fallback { value: T, reason: FallbackReason },
}

impl<T> ValueSource<T> {
    /// Borrow the carried value. Works for non-`Copy` payloads such as paths.
    pub fn value_ref(&self) -> &T {
        match self {
            Self::Authored { value, .. }
            | Self::Measured { value, .. }
            | Self::Fallback { value, .. } => value,
        }
    }
}

impl<T: Copy> ValueSource<T> {
    pub fn value(self) -> T {
        match self {
            Self::Authored { value, .. }
            | Self::Measured { value, .. }
            | Self::Fallback { value, .. } => value,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AuditError {
    BlockCountMismatch {
        file: String,
        actual: usize,
        expected: usize,
    },
    DuplicateBlockIndex {
        file: String,
        index: usize,
    },
    DuplicateFile {
        file: String,
    },
}

impl fmt::Display for AuditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BlockCountMismatch {
                file,
                actual,
                expected,
            } => write!(
                f,
                "block audit mismatch in {file}: {actual} entries for {expected} blocks"
            ),
            Self::DuplicateBlockIndex { file, index } => {
                write!(f, "duplicate block index {index} in {file}")
            }
            Self::DuplicateFile { file } => write!(f, "duplicate file audit entry for {file}"),
        }
    }
}

impl std::error::Error for AuditError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reason_id_as_str_is_stable() {
        let pairs = [
            (ReasonId::NifUnsupportedBlock, "NIF_UNSUPPORTED_BLOCK"),
            (ReasonId::NifUnsupportedVersion, "NIF_UNSUPPORTED_VERSION"),
            (ReasonId::NifBrokenBody, "NIF_BROKEN_BODY"),
            (ReasonId::NifTruncated, "NIF_TRUNCATED"),
            (ReasonId::NifUndocumentedField, "NIF_UNDOCUMENTED_FIELD"),
            (ReasonId::NifInvalidString, "NIF_INVALID_STRING"),
            (
                ReasonId::NifStringLengthDesync,
                "NIF_STRING_LENGTH_DESYNC",
            ),
            (ReasonId::NifDesync, "NIF_DESYNC"),
            (ReasonId::ShnTruncated, "SHN_TRUNCATED"),
            (ReasonId::ShnLengthMismatch, "SHN_LENGTH_MISMATCH"),
            (ReasonId::ShnZeroLength, "SHN_ZERO_LENGTH"),
            (
                ReasonId::ShnAlternateContainer,
                "SHN_ALTERNATE_CONTAINER",
            ),
            (ReasonId::ShnRowDataShort, "SHN_ROW_DATA_SHORT"),
            (ReasonId::QuestContainer, "QUEST_CONTAINER"),
            (ReasonId::ShnUnknownType, "SHN_UNKNOWN_TYPE"),
            (ReasonId::ShnTrailingBytes, "SHN_TRAILING_BYTES"),
            (ReasonId::MapUnknownLine, "MAP_UNKNOWN_LINE"),
            (ReasonId::MapUnknownKey, "MAP_UNKNOWN_KEY"),
            (ReasonId::MapInvalidNumber, "MAP_INVALID_NUMBER"),
            (ReasonId::AudioUnknownChunk, "AUDIO_UNKNOWN_CHUNK"),
            (ReasonId::AudioNotRiff, "AUDIO_NOT_RIFF"),
            (
                ReasonId::McoUninterpretedPayload,
                "MCO_UNINTERPRETED_PAYLOAD",
            ),
            (ReasonId::CorpusMissing, "CORPUS_MISSING"),
        ];
        for (id, expected) in pairs {
            assert_eq!(id.as_str(), expected);
        }
    }

    #[test]
    fn fallback_reason_ids_are_stable() {
        let pairs = [
            (FallbackReason::NoAuthoredUnit, "NO_AUTHORED_UNIT"),
            (FallbackReason::FontIniUnproven, "FONT_INI_UNPROVEN"),
            (FallbackReason::BgmVolumeUnit, "BGM_VOLUME_UNIT"),
            (FallbackReason::BgmDelayUnit, "BGM_DELAY_UNIT"),
            (FallbackReason::ZoneShapeUnit, "ZONE_SHAPE_UNIT"),
            (FallbackReason::UiPlacementUnproven, "UI_PLACEMENT_UNPROVEN"),
            (FallbackReason::UiFitUnproven, "UI_FIT_UNPROVEN"),
            (
                FallbackReason::WeaponFamilyUnproven,
                "WEAPON_FAMILY_UNPROVEN",
            ),
            (FallbackReason::AssetRootPrecedence, "ASSET_ROOT_PRECEDENCE"),
            (FallbackReason::VisualSignoffOpen, "VISUAL_SIGNOFF_OPEN"),
            (
                FallbackReason::PropColliderHeuristic,
                "PROP_COLLIDER_HEURISTIC",
            ),
            (FallbackReason::AudioSemanticsOpen, "AUDIO_SEMANTICS_OPEN"),
            (
                FallbackReason::ScriptTransitionDefault,
                "SCRIPT_TRANSITION_DEFAULT",
            ),
        ];
        for (reason, expected) in pairs {
            assert_eq!(reason.as_str(), expected);
        }
    }

    fn audit_with_three_blocks() -> BlockAudit {
        let mut audit = BlockAudit::new("test.nif", 3);
        audit.record(0, "NiNode", BlockDisposition::Rendered);
        audit.record(1, "NiTriShape", BlockDisposition::Evaluated);
        audit.record(
            2,
            "NPTR_ISShader_v2",
            BlockDisposition::Documented {
                reason: ReasonId::NifUndocumentedField,
            },
        );
        audit
    }

    #[test]
    fn block_audit_requires_exact_count() {
        let mut audit = audit_with_three_blocks();
        audit.block_count = 4;
        assert_eq!(
            audit.validate(),
            Err(AuditError::BlockCountMismatch {
                file: "test.nif".into(),
                actual: 3,
                expected: 4,
            })
        );
    }

    #[test]
    fn block_audit_rejects_duplicate_index() {
        let mut audit = audit_with_three_blocks();
        audit.entries[2].0 = 1;
        assert_eq!(
            audit.validate(),
            Err(AuditError::DuplicateBlockIndex {
                file: "test.nif".into(),
                index: 1,
            })
        );
    }

    #[test]
    fn block_counts_sum_to_total() {
        let counts = audit_with_three_blocks().counts();
        assert_eq!(counts.rendered, 1);
        assert_eq!(counts.evaluated, 1);
        assert_eq!(counts.documented, 1);
        assert_eq!(counts.total(), 3);
    }

    #[test]
    fn file_audit_requires_one_disposition_per_file() {
        let mut audit = FileAudit::default();
        audit.record_file("a.nif", Disposition::Parsed);
        audit.record_file("a.nif", Disposition::Rejected {
            reason: ReasonId::NifTruncated,
        });
        assert_eq!(
            audit.validate(),
            Err(AuditError::DuplicateFile {
                file: "a.nif".into()
            })
        );
    }

    #[test]
    fn value_source_preserves_value() {
        let values = [
            ValueSource::Authored {
                value: 1.66f32,
                link: "ChrBasicEquip",
            },
            ValueSource::Measured {
                value: 1.66,
                evidence: "side-by-side",
            },
            ValueSource::Fallback {
                value: 1.66,
                reason: FallbackReason::NoAuthoredUnit,
            },
        ];
        for source in values {
            assert_eq!(source.value(), 1.66);
        }
    }

    #[test]
    fn report_contains_reasons_and_escapes_json() {
        let mut audit = FileAudit::default();
        audit.record_file("a\"b.nif", Disposition::Rejected {
            reason: ReasonId::NifTruncated,
        });
        audit.record_blocks(audit_with_three_blocks());
        audit.validate().unwrap();
        let markdown = audit.to_markdown();
        assert!(markdown.contains("NIF_TRUNCATED"));
        assert!(markdown.contains("| test.nif | 3 |"));
        let json = audit.to_json();
        assert!(json.contains("a\\\"b.nif"));
        assert!(json.contains("\"counts\""));
        assert!(json.contains("\"documented_field_count\""));
    }
}
