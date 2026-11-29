# Port architecture and foundation plan

Stand: 2026-11-29. Status: **Vorschlag, noch nicht implementiert.** Abgenommen von User:Plan zuerst, Feature-Slices einfrieren, bis F0 gruen ist.

Dieses Dokument ist die architektonische Entscheidungsvorlage. Die ausfuehrbareSpezifikation fuer den ersten Schritt liegt in `docs/specs/F0.md`. Bei Widerspruch gilt: diese Datei > MILESTONES > DECISIONS > Specs.

---

## 0. Kurzfassung

Wir haben kein Parsing-Problem im Sinne von "zu wenig Code". Wir haben ein **Accounting- und Schichten-Problem**:

1. Parser sind teils laut, teils still. Das gleiche Repository hat zwei Fehlerphilosophien.
2. Die Dictionary- und Arbeitsregeln (D0067, D0088) stehen in Docs, sind aber nicht im Code enforced.
3. Der Bevy-Prozess ist gleichzeitig CLI, Asset-Loader, Datenbank, Renderer, Controller und Feature-Code.
4. Sweeps existieren und sind gut, sind aber lose Werkzeuge ohne Gate.
5. Die Planungsdoku ist gitignored. Ein frischer Clone weiss nicht, was der Port vorhat.

Zielzustand: eine **schichtige, testbare Basis**, auf der Commander und Worker nur noch verdrahten. Nicht "100 % der Dateien parsen", sondern **100 % der Dateien und Bloecke accounted**. Ein Block oder String verschwindet nie ohne typisierten Grund.

---

## 1. Belege fuer den Ist-Zustand

| Befund | Beleg |
|---|---|
| `game/src/main.rs` hat 9.987 Zeilen, 34 von 47 Commits haben sie angefasst | `git log --oneline -- game/src/main.rs`, `Measure-Object` |
| NIF-Blockparser hat 3.555 Zeilen, **keine** Unit-Tests; die 99,76 % come von einem manuellen CLI-Sweep | `crates/fiesta-nif/src/blocks.rs`, `tools/nifdump/src/main.rs:933–1057` |
| Sweep-Blocks exitet nur bei `broken != 0`, unsupported ist "IN PROGRESS" und exit 0 | `tools/nifdump/src/main.rs:1049–1056` |
| 16 verwerfende `let _ = reader.…`-Stellen in `blocks.rs`, 2 im Header | `crates/fiesta-nif/src/blocks.rs:1203,1342–1348,1381,1386,1387,1409,1646,2042,2497,2916,3213`, `header.rs:106,151` |
| Strings mit `from_utf8_lossy`, nicht deodierbare Bytes werden still ersetzt | `crates/fiesta-nif/src/reader.rs:79–86` |
| SHN ist laut (`UnknownType`, `TrailingBytes`), SHMD/INI ist still | `fiesta-shn/src/lib.rs:82–92,161,407`; `fiesta-map/src/lib.rs:122–124,229,240–245,143–147` |
| D0088 behauptet `BlockDisposition`/`BlockAudit`/`audit_blocks` als implementiert; im Rust-Code gibt es das nicht | `docs/DECISIONS.md:2066–2104`, `docs/specs/M9.5.md:27–31`, repo-weiter Grep: 0 Treffer |
| D0067 verbietet kalibrierte Konstanten, gleichzeitig stehen sie im Controller | `main.rs:3465–3485`: `UNITS_PER_METRE 45.5`, `CHARACTER_SCALE 1.66`, `WALK_SPEED 170`, `STEP_HEIGHT 35`, `LAYER_TOLERANCE 60` |
| 21 `TWEAK`-Marker und Dateinamen-Sonderfaelle (horse, sanctuary, elder, 1.tga, Phino, DECOR-Blacklist, Texture-Rewrites) | `main.rs:3576,3615,4843–4856,4883–4894,5884–5888,9127`, `ui.rs`, `fonts.rs`, `ambience.rs`, `bgm.rs`, `fiesta-audio/*` |
| Fester DXT1-Decoder und TTF-Tabellen-Parsing im Spielprozess | `main.rs:7682–7730,7797–7798`, `fonts.rs:278–317` |
| Keine CI, keine Snapshot-/Golden-Tests, kein `tests/`-Verzeichnis, 98 Tests fast alle mit synthetischen Bytes | `git ls-files` ohne `.github/`, `tools/hooks/pre-commit:7–10` regeneriert nur README |
| Docs gitignored, Hook hat Guard dafuer | `.gitignore:3`, `tools/hooks/pre-commit:6–7` |
| Doc-Zahlen driftend: 44 / 71 / 98 Tests, 15 broken vs. Ueberschrift "Broken (18)", MAP_STATUS veraltet | `MILESTONES.md:171`, `DECISIONS.md:2139`, `MISSING.md:6,49`, `MILESTONES.md:95` |
| `shndump --inventory` exitet wegen der 4 bekannten Fehler immer ungleich 0, wird aber mit ignoriertem Exit benutzt | `tools/shndump/src/main.rs:218–222`, `docs/SHN_INVENTORY.md:3` |

Das ist nicht "ein bisschen unordentlich". Das ist ein Fundament, auf dem Regeln stehen, die der Code nicht kennt.

---

## 2. Zielmodell: fnf Schichten

Abhaengigkeiten zeigen immer nach unten. Eine Schicht darf niemals nach oben oder seitwaerts greifen.

```
L4  game/                 App-Setup, CLI, ECS-Systeme, States. Kein Parser, keine SHN-Felder.
    |
L3  fiesta-runtime        Bevy-Asset-Loader, Komponenten, Ressourcen, Umwandlung in ECS.
    |
L2  fiesta-links          VFS/Root-Praedenz, Registries, authored Datalinks, Fallback-Typen.
    |
L1  fiesta-{nif,shn,map,audio,image,font,mco}   Reine Parser. &[u8] -> Typ oder Fehler.
    |
L0  fiesta-core           Fehlertyp, Cursor, Disposition/Audit, Encoding, Pfadtypen.
```

### 2.1 Schichtenregeln

| Schicht | Erlaubt | Verboten |
|---|---|---|
| L0 | primitive Typen, `std`, Encoding | Bevy, I/O, Spielfeatures, Dateinamen-Sonderfaelle |
| L1 | `fiesta-core`, Format-Spezifikation | Bevy, Dateisystem, Pfad-String-Argumente, stilles Wegwerfen |
| L2 | L0+L1, Root-Pfade, SHN-Registries, Datalinks | Bevy, Rendering, neue magic numbers |
| L3 | L0+L2, Bevy | eigene Binaerinterpretation, SHN-Spaltennachschlagen aus `main.rs` |
| L4 | L3, CLI, ECS-Systeme | direkter Block-/Byte-Zugriff, rohe SHN-Zeilen |

### 2.2 Crate-Zuordnung

| Heute | Ziel | Aenderung |
|---|---|---|
| `crates/fiesta-nif` | L1 `fiesta-nif` inkl. `kfm.rs` | Audit ergaenzen, unbekannte Bloecke typisiert, `reader::string()` strict |
| KF-Logik in `game/src/skin.rs:151–202` | L1 `fiesta-nif::kf` | KF ist eine NIF-Datei; Evaluation bleibt in L3 |
| `crates/fiesta-shn` | L1 `fiesta-shn` | bleibt, `values.rs` wird L2-kompatibel exportiert |
| `crates/fiesta-map` | L1 `fiesta-map` | SHMD/INI still -> laut, `parse_num` kein `0.0` mehr |
| `crates/fiesta-audio` | L1 `fiesta-audio` | bleibt, MCO als `fiesta-mco` ergaenzen |
| DXT1 in `main.rs:7682+` | L1 `fiesta-image` | eigener Crate, Faelle wie `NiSourceCubeMap` dokumentieren |
| TTF in `fonts.rs:278+` | L1 `fiesta-font` | Tabelle typisiert, `unwrap_or(0)` raus |
| `ShnRegistry` in `main.rs:1444+` | L2 `fiesta-links` | alle Registries und Cross-Format-Links an einen Ort |
| `game/src/main.rs` (9.987 Zeilen) | L3/L4, mehrere Module | CLI separat, App separat, Features je Modul, langfristig eigene Crates |

Das ist eine **Verschiebung**, kein Neuschreiben. Jeder Slice darf nur eine Schicht gleichzeitig anfassen.

---

## 3. Accounting: D0088 wirklich umsetzen

### 3.1 Typen (in L0)

```rust
pub enum Disposition {
    Parsed,
    ParsedWithGap { reason: GapReason },
    Rejected { reason: RejectReason },
}

pub enum BlockDisposition {
    Rendered,
    Evaluated,
    Documented { reason: &'static str },
    AuthoredHidden { reason: &'static str },
}

pub struct BlockAudit {
    pub file: String,
    pub block_count: usize,
    pub entries: Vec<(usize, String, BlockDisposition)>,
}
```

Invarianten, die im Code geprueft werden, nicht in Prosa:

- `entries.len() == block_count` fuer jede geladene NIF.
- `sum(Disposition) == anzahl dateien im Korpus`. Keine Datei ist "unbekannt".
- Jeder `Documented`-Grund hat eine ID, die in `docs/MISSING.md` oder `docs/formats/nif.md` steht.
- Ein unbekannter Block ist Default `Rejected`, nie `ParsedWithGap` ohne Grund.

### 3.2 Sweep-Gate

Ein CLI statt vier:

```
fiestadump --sweep --all --client <COMPACT/Client> --server <COMPACT/Server>
           --report docs/generated/FORMAT_COVERAGE.md --json docs/generated/coverage.json
```

Deckt SHN, NIF, KFM/KF, SHMD/INI/HTD/SHBD, Audio (WAV/MP3/MSS/MCO), DDS/TGA/BMP, TTF. Ein Report, stabile Reason-IDs, exit codes:

- `0`: alle Dateien und Bloecke accounted.
- `1`: unaccounted Bytes, Bloecke oder Dateien.
- `2`: Korpus/Input fehlt (Sauber fehlgeschlagen, nicht "gruen").

`tools/verify` fuehrt in einem Befehl: `cargo build --workspace`, `cargo test -q --workspace`, `fiestadump --sweep --all`, `mapreport eld/rou/urg/adl`, Doc-Konsistenz (Testzahlen, Broken-Zaehlung, generierte Tabellen). Das gleiche Skript laeuft im Pre-Commit-Hook und in CI. Damit kann kein Worker mehr "irgendwie gruen" melden.

---

## 4. Fehlerphilosophie, vereinheitlicht

| Format | Heute | Ziel |
|---|---|---|
| SHN | `UnknownType`, `TrailingBytes`, laut | bleibt, 4 Fehler als `Rejected{reason}` in den Report, nicht als stiller Exit |
| NIF | `UnsupportedBlock`, 18 verworfene Felder, `from_utf8_lossy` | unknown => Fehler, Felder => `Documented` mit Reason, Strings => strict + `Rejected{invalid_encoding}` |
| SHMD/INI | unbekannte Zeilen/Keys still skip, `parse_num -> 0.0` | `Documented{reason}` oder Fehler, kein Default 0 |
| HTD | `Option`, `None` bei Laengenfehler | `Result`, `Rejected{reason}` |
| Audio |chunk-level Fehler teils toleriert | `Disposition` pro Datei, MCO eigener Crate |
| DDS/TGA/TTF | Decoder im Spiel, `unwrap_or(0)` | eigene Crates, Fehler typisiert |

Default-Regel: **unknown ist Fehler**. Ausnahmen brauchen eine authored Begruendung und eine Reason-ID im Report.

---

## 5. Konstanten und Fallbacks

D0067 bleibt, aber wir machen ihn im Typ sichtbar:

```rust
pub enum ValueSource<T> {
    Authored { value: T, link: &'static str },      // SHN/NIF-Feld oder Dateiname aus dem Asset
    Measured { value: T, evidence: &'static str },  // Original-Client-Messung, reproduzierbar
    Fallback { value: T, reason: &'static str },    // bewusst markiert, kein Datalink vorhanden
}
```

Keine nackten `f32`-Konstanten in L3/L4. Jeder der 21 `TWEAK`-Marker bekommt eine dieser Quellen oder wird entfernt. Konkret zu klären:

- `UNITS_PER_METRE`, `CHARACTER_SCALE`, `WALK_SPEED`, `STEP_HEIGHT`, `LAYER_TOLERANCE`: `Measured` mit Beleg oder `Fallback` mit Grund. M5.4 entscheidet ueber die Einheiten.
- `BLINK_*`: soweit aus KFs belegt `Authored`, der 4-s-Fallback bleibt `Fallback`.
- `Sky scale 90000`, `MENU_CAM_AXIS`, `DECOR`-Blacklist, `MIN_UP 0.55`: `Fallback` mit Reason-ID, oder aus authored Daten ersetzen.
- Dateinamen-Sonderfaelle (`horse`, `sanctuary`, `elderinground`, `1.tga`, `Phino`, `_S_`/`_C_`, `25detail`): nur `Authored`, wenn ein SHN-/NIF-Feld oder eine reproduzierbare Messung dahintersteht, sonst `Fallback`.

`fiesta-links` ist der einzige Ort, an dem diese `ValueSource`-Werte erzeugt werden. L4 konsumiert sie nur noch.

---

## 6. Doku und Agenten-Workflow

Heute ist alles normative Wissen gitignored. Das ist der Grund, warum Worktrees auf alten Commits das SHN-Inventory nicht sehen und warum D0088 als Implementierung behauptet werden kann, ohne dass es Code gibt.

Vorschlag, braucht noch deine Freigabe:

- **Tracked werden**: `docs/PLAN.md` (kompakte Phasenuebersicht aus diesem Dokument), `docs/formats/*.md` (ein Spec pro Format), `docs/FORMAT_COVERAGE.md` (generiert), `docs/specs/F0.md`.
- **Lokal bleiben**: DECISIONS, QUIRKS, M2_RESEARCH, Screenshots, STATUS/TODO/REPORT.
- README-Progress wird nur noch aus dem generierten Coverage-Report plus MILESTONES erzeugt, nicht aus einer Datei, die niemand im Clone hat.
- Commander liest `STATUS.md`, `MILESTONES.md`, `docs/formats/<fmt>.md` und den Coverage-Report. Worker bekommt nur die Spec und darf keine Architektur entscheiden.
- Ein Slice gilt erst als abgenommen, wenn `tools/verify` gruen ist. Kein "Screenshot sieht gut aus" allein.

Freeze (ab heute): keine neuen M2/M4/M8/M9-Slices, bis F0 abgenommen ist. Laufende uncommitted Arbeit in `sunny-river` bleibt unangetastet und wird nach F0 integriert.

---

## 7. Phasen, nicht Features

| Phase | Name | Definition of done |
|---|---|---|
| **F0** | Foundation / Accounting | Audit-Typen real, unified Sweep, harter Gate, SHMD/INI laut, 4 SHN-Rejections dokumentiert, `tools/verify` in Hook+CI (lokal), Doc-Zahlen konsistent |
| F1 | Formate | Jedes Format hat `docs/formats/<fmt>.md`, 100 % accounting, Image/Font/MCO aus `main.rs` raus |
| F2 | Links | `fiesta-links` besitzt alle Datalinks und `ValueSource`, 21 TWEAK-Marker aufgeloest oder begruendet |
| F3 | Runtime | Bevy-Loader und ECS in `fiesta-runtime`, `main.rs` unter 500 Zeilen, keine Parser im Spielprozess |
| F4 | Features | M2/M4/M8/M9 wieder frei, Worker verdrahtet nur noch gegen L2/L3 |

F0 ist kein Milestone im alten Sinn, sondern ein **Gate**. MILESTONES bekommt einen Cross-cutting-Eintrag `C2 Foundation (F0)`. Erst wenn C2 gruen ist, werden weitere Slices freigegeben.

---

## 8. Risiken und Non-Goals

- **100 % parsen ist unmöglich.** Kaputte und verwaiste Dateien gehoeren zum Korpus. Ziel ist 100 % *accounting*.
- **Kein Big-Bang.** Jeder Schritt verschiebt genau eine Schicht oder ein Format und lasst `tools/verify` gruen.
- **Nichts wird geloescht.** Tweaks werden begruendet oder umgesiedelt, nicht still entfernt. Kein History-Rewrite.
- **Performance ist nicht F0.** 54 FPS auf Eld bleiben registriert, aber kein Abnahmekriterium der Basis.
- **Keine neuen Features waehrend F0.** Das ist der Punkt des Freeze.

---

## 9. Externe Referenzen (Workflow, nicht Code)

- `rrt2-decomp` (Rust, wgpu, Railroad Tycoon II): Phasen 0 Foundation → 1 Formate → 2 Subsystem-Specs → 3 Renderer → 4 vertical slice. Layout mit `rt2-formats` (reine Parser), `rt2-sim` (kein I/O, kein Rendering), `rt2-oracle` (Differential-Harness). "Spec before code". https://github.com/pedryvo/rrt2-decomp
- SCP:CB in Rust/Bevy (subaksu, 2026): 113 RMesh- und 56 `.x`-Dateien vollstaendig vermessen, bevor ein Parser geschrieben wurde; 16 Dateien mit verwaisten Klammern haetten einen strengen Parser 29 % des Korpus ablehnen lassen; eine Datei war 0 Bytes und wurde mit typisiertem Fehler abgelehnt. https://sukiyaki.fr/en/posts/scpcb-bevy/
- `rea-games`: Record → Spec → Port → Verify gegen exakte Traces; Ports werden absichtlich kaputt gemacht, um zu beweisen, dass Tests schlagen. https://github.com/erkamyaman/rea-games
- `GunZRs`, `ByroRedux`: Rust-Ports, die Asset-RE/Investigation getrennt vom Spielcrate fuehren und aus einer legitimen Installation lesen. https://awesomerea.com/projects/gunzrs/

Der transferable Satz: **das ganze Korpus vor dem Parser messen kostet einen Tag und spart Wochen stiller Bugs.** Genau das wollen wir mit dem unified Sweep institutionalisieren.
