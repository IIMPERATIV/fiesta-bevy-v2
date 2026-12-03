---
id: F2
title: Authored link layer
category: project
status: done
closed: 2026-11-29
evidence:
  - crates/fiesta-links
  - docs/PLAN.md
---
# F2 — Authored link layer

> Historical note (2026-12-04): this task cites `reference/docs/SHN_INVENTORY.md`.
> That archive was removed with the v1 tree. The current inventory is generated
> with `shndump --inventory <COMPACT> --encoding cp949`; regenerate it before
> using any SHN column from this document.

**Spezifikation, verbindlich fuer die Implementierung.** Stand: 2026-11-29.
Autor: Commander Fiesta-Port. Zielgruppe: Worker, der diese Datei als einzige
Entscheidungsgrundlage bekommt. Keine offenen Entscheidungen: was nicht
belegt ist, steht in Abschnitt 6 mit fester Behandlung.

**Voraussetzung:** F0 und F1 sind gruen. 36.800 Dateien accounted, 36.796
geparst, 3 dokumentierte Luecken, 1 Rejection (`Sample Music.wav`). Alle
Parser laufen. F2 aendert keine Parser und keine Parsing-Ergebnisse.

Dies ist eine Fundamentschicht fuer das **vollstaendige Offline-RPG**. Ziel des
Projekts ist nicht ein Asset-Reader, sondern das ganze Spiel mit dem originalen
Verhalten. F2 macht die authored Datenlinks fuer die spaetere Spielschicht
verfuegbar, nicht mehr und nicht weniger.

**Ziel:** Alle Entscheidungen, die heute in `game/src/main.rs` und den
Audio-/UI-Modulen verstreut liegen, wandern in **eine** Schicht:
`crates/fiesta-links`. Danach konsumiert die Spielschicht nur noch typisierte
Links. Ein Wert ist entweder authored, reproduzierbar gemessen oder als
Fallback markiert. Nie wieder ein nackter Kalibrierungswert ohne Quelle.

---

## 0. Umfang und Commander-Entscheidungen

**In F2:** ein Wertetyp, ein Crate `fiesta-links`, Migration der Pfad- und
Datenlink-Helfer aus `game/src`, Aufraumen der 22 `TWEAK`-Marker nach
Abschnitt 6.

**Nicht in F2:** Bevy-Asset-Loader, ECS-Komponenten, `AppMode`, Rendering,
Map-Bake, Animationsevaluation, neue Features. Das ist F3/F4.

**Entscheidungen, die der Worker nicht trifft:**

1. **Ein Wertetyp.** `fiesta_core::ValueSource<T>` ist der einzige Traeger.
   `fiesta_shn::values::AuthoredU32` bleibt der typisierte SHN-Rohwert
   (`raw + Unit + Source`) und wird in `ValueSource<AuthoredU32>` gewickelt.
   Es gibt danach kein zweites `Source`- oder `Unit`-Feld ausserhalb von
   `fiesta-core` / `fiesta-shn::values`.
2. **Fallbacks werden nicht geloescht.** Ein `TWEAK` ohne belegbare Quelle
   wird `ValueSource::Fallback { reason }` mit einer stabilen ID aus 6.1.
   Er wird nicht auf `0` gesetzt, nicht geraten und nicht erfunden.
3. **Dateinamen-Sonderfaelle sind nur erlaubt, wenn sie aus den Assets
   kommen** (`ChrBasicEquip`, `MobViewInfo.FileName`, `HairInfo`,
   `FaceInfo`, `MapLinkPoint`, `TownPortal`). Alles andere ist
   `Fallback` mit Grund. `horse`, `sanctuary`, `elderinground`, `1.tga`,
   `Phino`, `_S_`/`_C_` und `25detail` werden einzeln entschieden.
4. **Root-Kollisionen bleiben getrennt.** Client- und Server-Tabellen mit
   gleichem Namen werden nie still zusammengefuehrt. `fiesta-links` trägt
   den Root im Typ, nicht im Dateinamen.
5. **Kein Feature-Slice parallel zu F2.** Der Gate ist `tools/verify`.

---

## 1. Ziel und Abnahmekriterium

| # | Kriterium | Nachweis |
|---|---|---|
| A1 | `fiesta-links` existiert als Workspace-Mitglied, haengt an `fiesta-core`, `fiesta-shn`, `fiesta-map`, `fiesta-nif`, aber **nicht** an Bevy | `Cargo.toml`, `cargo tree -p fiesta-links` |
| A2 | `ValueSource<T>` ist der einzige Traeger fuer ehemalige Konstanten. Kein `const X: f32 = ...` mehr in `game/src` ausser Shader-/UI-Layout-Konstanten ohne Datenbezug | `grep`, Code-Review |
| A3 | Alle 12 Klassen-Geschlecht-Kombinationen loesen Set-NIF, KFM, Haar und Gesicht ueber SHN-Links; Browser und M4.4 unveraendert | Headless-Laeufe aus 7.3 |
| A4 | Alle 70 `HairInfo`-Zeilen und 48 `FaceInfo`-Zeilen loesen ihre Pfade wie vorher. Keine Regression bei `_S_`/`_C_`, `1.tga` oder `Phino` | Report + Screenshots |
| A5 | `MapInfo.RegenX/Y`, `Sight`, `MapLinkPoint` und `TownPortal` kommen aus `fiesta-links`; vier `mapreport`-Laeufe gruen | `mapreport` |
| A6 | Jeder verbleibende `TWEAK` hat eine `FallbackReason` und einen Satz Beleg im Spec. Kein Marker verschwindet still | `grep -r TWEAK`, Abschnitt 6 |
| A7 | `cargo build --workspace`, `cargo test -q --workspace`, `fiestadump --sweep --all`, `tools/verify` gruen; Report unveraendert | Gate-Protokoll |

---

## 2. Datenquellen (aus der generierten SHN-Inventur, verbindlich)

| Link | Tabelle / Feld | Root |
|---|---|---|
| Klasse → Set | `ChrBasicEquip.ChrClass/MSetNo/FSetNo` (6 Zeilen) | Client |
| Startausruestung | `ChrCreateEquip.ChrClass/IsMale/Equ_*` (12 Zeilen) | Client |
| Aktor | `MobViewInfo.FileName` (2.878 Zeilen), `MobViewInfo.InxName`, `NPCViewInfo.Equ_*` | Client |
| Kopf | `FaceInfo.FM_*`, `FT_*` (48 Zeilen) | Client |
| Haar | `HairInfo.IndexName/HairName/*Tex/acModelName_*` (70 Zeilen), `HairColorInfo` | Client |
| Karte | `MapInfo.RegenX/RegenY/Sight/MapFolderName` (138 Zeilen) | Client |
| Navigation | `MapLinkPoint.MLP_*` (16.851 Kanten), `TownPortal` | Client |
| BGM | `MapViewInfo.BGM_Name_01/02/03/BGMDlyTime/BGMVol` (138 Zeilen) | Client |
| Aktionen | `ActionViewInfo.nEventCode/nAfterCode/LinkActionIndex` (105 Zeilen) | Client |
| Items | `ItemViewInfo.IconFile/IconIndex/MSetNo/FSetNo` (14.999 Zeilen) | Client |
| Schriften | `FontSet.FS_FontName/FS_Size/FS_Bold/FS_Italic` (2 Zeilen) | Client |

Die Spalte `Root` aus dem Inventory entscheidet. Bei Kollisionen
(`MobInfo`, `ItemInfo`, `ActionViewInfo`, `FaceInfo`, `HairInfo`,
`MapLinkPoint`, `NPCViewInfo`) wird die Client-Variante fuer den Offline-Client
verwendet, die Server-Variante bleibt als eigener Wert erreichbar.

Client-Root: `maps/manifest.ini`, kanonisch `COMPACT/Client`.

---

## 3. Rust-Typen und Signaturen

Ablage: `crates/fiesta-links/src/lib.rs` mit Modulen `root`, `character`,
`map`, `combat`, `item`, `audio`, `font`.

```rust
// bleibt in fiesta-core, hier nur zur Erinnerung:
pub enum ValueSource<T> {
    Authored { value: T, link: &'static str },
    Measured { value: T, evidence: &'static str },
    Fallback { value: T, reason: FallbackReason },
}

// neu in fiesta-core:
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
}
```

`crates/fiesta-links/src/root.rs`:

```rust
pub struct AssetRoot {
    client: PathBuf,
    server: PathBuf,
}

impl AssetRoot {
    pub fn from_manifest(path: &Path) -> Result<Self, LinkError>;
    pub fn resolve(&self, relative: &str) -> Option<PathBuf>;
    pub fn resolve_case_insensitive(&self, relative: &str) -> Option<PathBuf>;
    pub fn prefer_canonical(&self, path: &Path) -> PathBuf;
}
```

`character.rs`, `map.rs`, `combat.rs`, `item.rs`, `audio.rs`, `font.rs`
liefern je eine Registry mit `ValueSource<T>`-Rueckgaben. Beispiel:

```rust
pub struct CharacterLinks<'a> {
    basic: &'a ShnTable,
    create: &'a ShnTable,
    face: &'a ShnTable,
    hair: &'a ShnTable,
    hair_color: &'a ShnTable,
}

impl<'a> CharacterLinks<'a> {
    pub fn new(reg: &'a ShnRegistry) -> Result<Self, LinkError>;
    pub fn body(&self, class: usize, female: bool) -> Result<ValueSource<PathBuf>, LinkError>;
    pub fn face(&self, class: usize, female: bool, grade: usize) -> Result<ValueSource<PathBuf>, LinkError>;
    pub fn hair(&self, class: usize, female: bool, selector: &str) -> Result<Vec<ValueSource<PathBuf>>, LinkError>;
    pub fn default_hair_color(&self) -> ValueSource<&'static str>;
}
```

`LinkError` ist ein typisierter Fehler mit `MissingTable`, `MissingColumn`,
`MissingRow`, `AmbiguousRoot`, `InvalidLink`. Fehlende Werte werden nie als
`Ok(Default::default())` zurueckgegeben.

---

## 4. Verarbeitungsschritt je Datalink

**DL1 — Wertquelle erzwingen.** Jeder ehemalige `const` in `game/src` wird
einem der drei Zustaende zugeordnet. `Authored` braucht ein Feld aus
Abschnitt 2. `Measured` braucht eine reproduzierbare Messung im Spec.
`Fallback` braucht eine ID aus 6.1. Kein vierter Zustand.

**DL2 — Root-Auflösung.** `AssetRoot::resolve` ersetzt die direkten
`PathBuf`-Bastarden in `main.rs`. Gross-/Kleinschreibung und fehlende
Endungen werden im Crate geloest, nicht im Aufrufer. `sanctuary.nif`
bekommt nur dann eine Sonderregel, wenn sie aus `MapInfo` oder einer
Messung kommt, sonst `Fallback{AssetRootPrecedence}`.

**DL3 — Character.** `ChrBasicEquip` liefert Set-Nummern, `ChrCreateEquip`
die Ausruestung, `FaceInfo` FM/FT pro Klasse und Geschlecht, `HairInfo`
Front/Bottom/Top/Acc und `HairColorInfo` die Dyes. Die `_S_`/`_C_`-Praefixe
und der `1.tga`-Platzhalter bleiben im Crate, aber als authored Regeln mit
Beleg aus den NIF- und SHN-Daten.

**DL4 — Map.** `MapInfo` liefert Spawn und Sicht, `MapLinkPoint` den Graph,
`TownPortal` die Portale, `MapViewInfo` BGM und Delay. `horse` und
`elderinground` werden pro Fall entschieden: authored, wenn ein Feld oder
eine reproduzierbare Messung vorliegt, sonst Fallback.

**DL5 — Rest.** `ActionViewInfo` fuer Aktionen, `ItemViewInfo` fuer Icons und
`FontSet` fuer Schriftgroessen. `MapViewInfo.BGMVol/BGMDlyTime` bleiben
bewusst bei `fiesta-audio`: dieses Crate liest die Tabelle bereits und besitzt
die BGM-Interpretation. Ein zweiter Leser in `fiesta-links` waere genau die
Doppelung, die F2 vermeiden soll. Wo die Einheit fehlt, bleibt der Wert
`Fallback` mit der passenden ID.

**DL6 — Aufraeumen.** Nach DL1-DL5 zeigt `grep -r TWEAK game/src crates`
nur noch Marker, die in Abschnitt 6 mit ID und Grund stehen. Die Spielschicht
ruft `fiesta-links` und rechnet nicht mehr selbst mit SHN-Zeilen.

---

## 5. Bekannte Fallen

- Zwei Wertetypen duerfen nicht nebeneinander stehen bleiben. `AuthoredU32`
  ist ein Rohwert, `ValueSource` ist der Traeger.
- `MobViewInfo.FileName` weicht bei 238/2.878 Zeilen von `InxName` ab. Nie
  `InxName` als Modellpfad nehmen.
- `FaceInfo` hat FM/FT pro Klasse **und** Geschlecht. Ein Default fuer alle
  12 Kombinationen ist falsch.
- `HairInfo` hat set-only Frisuren ohne eigenes NIF. Diese muessen weiterhin
  aus dem Set-NIF kommen.
- `1.tga` ist ein Platzhalter auf der Gesichtsplatte, keine echte Textur.
- `Phino -> Pino.nif` ist ein Ordner-Fallback, der aus den Assets kommt,
  nicht erfunden.
- `sanctuary.nif` hat heute eine harte Bevorzugung des kanonischen Roots.
  Das ist ein Kandidat fuer `Fallback{AssetRootPrecedence}`, kein Datalink.
- `BLINK_LOOP` und die Rampe sind heute markierte Fallbacks aus NPC-Idles.
  Sie bleiben Fallback, bis eine authored Blink-Spur fuer Stand-KFs belegt
  ist.
- CP949 in NIF-Namen und SHN-Texten: nie `from_utf8_lossy` ohne Zaehler.

---

## 6. Offene Groessen und erlaubte Fallbacks

| ID | Groesse | Status | Behandlung |
|---|---|---|---|
| U1 | `UNITS_PER_METRE`, `CHARACTER_SCALE`, `WALK_SPEED` | Kalibriert, Einheit nicht belegt | `Measured` mit Beleg aus D0048-D0051, oder `Fallback{NoAuthoredUnit}` wenn kein Beleg reproduzierbar ist |
| U2 | `STEP_HEIGHT`, `LAYER_TOLERANCE` | aus Kollisionskalibrierung | `Measured` mit D0046/D0048 oder `Fallback{NoAuthoredUnit}` |
| U3 | Blink-Zeiten | markierter Fallback aus NPC-KF | `Fallback{NoAuthoredUnit}`, bleibt sichtbar |
| U4 | `FontSet.FS_Size` Einheit px/pt | nicht belegt | `Fallback{FontIniUnproven}` |
| U5 | `MapViewInfo.BGMVol`, `BGMDlyTime` Einheiten | nicht belegt | `Fallback{BgmVolumeUnit}` / `Fallback{BgmDelayUnit}` |
| U6 | `AmbienceSound` Zonenform und Volume-Skala | nicht belegt | `Fallback{ZoneShapeUnit}` |
| U7 | UI-Panel-Positionen und Fit-Regel | Account-Panel 2015 gemessen (731.5, 435.5); Serverbuch/Exit/Spawn-Button offen (Binary-Evidence W1-2015) | `Measured` fuer `INPUT_OFFSET_2015`; `Fallback{UiPlacementUnproven}` fuer `INPUT_OFFSET_2008`, `SERVER_OFFSET`, `EXIT_OFFSET`, `SPAWN_APPS_OFFSET`; `Fallback{UiFitUnproven}` bleibt. `Option`/`OptionSet` sind nicht Teil des Account-Screens |
| U8 | `_One` Waffen-Familie | nicht belegt | `Fallback{WeaponFamilyUnproven}` |
| U9 | `sanctuary`, `horse`, `elderinground`, `DECOR` | teils Messung, teils keine Quelle | einzeln `Authored` mit Beleg oder `Fallback{AssetRootPrecedence}` |
| U10 | Sichtabnahme des bewegten Actors | offen (D0088) | `Fallback{VisualSignoffOpen}`, kein Feature-Input |
| U11 | `DECOR`-Liste, 100/250-Einheiten, `horse`/`elderinground`/`sanctuary` | gemessene Namens- und Groessenregeln ohne SHN-Spalte | `Fallback{PropColliderHeuristic}`. In F2.3 ergaenzt. |
| U12 | Audio-Semantik ohne Datenlink: Schwellen-Gating, `eSoundType`, parallele Dateischichten, Playlist-Verhalten | nicht belegt | `Fallback{AudioSemanticsOpen}`. In F2.4 ergaenzt. Der Audio-Crate bleibt der einzige Leser dieser Felder. |

Erlaubte Fallbacks in F2: genau diese vierzehn, mit stabiler ID. Keine weiteren.
`ScriptTransitionDefault` wurde in F4/S3 ergaenzt: die 60-Frame-Kamera-
Ueberblende steht nicht im Lua-Chunk und bleibt deshalb als Fallback sichtbar.
`TextureLocaleVariant` wurde in W1-2015 ergaenzt: eine fehlende Regional-
Variante (`Account_SvList_US.tga`) faellt auf die Basistextur
(`Account_SvList.tga`) zurueck; die Basistextur traegt die Dialog-Art an
denselben UVs, der Rueckfall wird beim Laden geloggt.

### `TWEAK`-Marker zu Fallback-ID

| Marker | Fallback-ID |
|---|---|
| M8.1 root-over-interface | `AssetRootPrecedence` |
| M8.2 T1 `dwVolume`-Skala | `BgmVolumeUnit` |
| M8.2 T2 Zonenshape / `fAngle` | `ZoneShapeUnit` |
| M8.2 T3/T4/T5 Gating, `eSoundType`, Dateischichten | `AudioSemanticsOpen` |
| M8.3 T1 `BGMVol` | `BgmVolumeUnit` |
| M8.3 T2 `BGMDlyTime` | `BgmDelayUnit` |
| M8.3 T3 Playlist | `AudioSemanticsOpen` |
| M9.1 U1/U2/U3/U6 UI | `UiPlacementUnproven` / `UiFitUnproven` |
| M9.1 U4/U5 Schrift | `FontIniUnproven` |
| W1-2015 Exit-Dialog-Textur | `TextureLocaleVariant` |
| M4.4-1 `_One` Waffenfamilie | `WeaponFamilyUnproven` |
| M4.4-F1 `NIF_PLAYER_CAPSULE` | Debug-Hook, kein Spiel-Fallback, bleibt als Schalter sichtbar |

Die Audio- und UI-Module werden dafuer nicht in F2 umgebaut. Sie bleiben aktive Migrations-Baseline fuer F4; die Zuordnung oben macht ihre Offenheit sichtbar, ohne sie zu erfinden.

---

## 7. Pruefplan

### 7.1 Build, Tests, Gate

1. `cargo build --workspace` sauber.
2. `cargo test -q --workspace` gruen (Baseline 148 + neue Tests).
3. `cargo run -q -p fiestadump -- --sweep --all ...` → 36.796 geparst, 1
   Rejection, Report ohne Diff nach Commit.
4. `cargo tree -p fiesta-links` enthaelt kein `bevy`.

### 7.2 Neue Unit-Tests

- `value_source_preserves_all_three_variants`.
- `fallback_reason_ids_are_stable` (alle zehn IDs aus 6.1).
- `asset_root_is_case_insensitive` mit synthetischem Temp-Root.
- `character_links_cover_twelve_combinations` mit den SHN-Zeilen aus 2.
- `file_name_differs_from_inx_name` (238/2.878 bewusst nicht verwechselt).
- `face_info_is_per_class_and_gender`.
- `no_naked_calibration_constant_in_game` (grep-Test oder Quell-Scan).
- `every_tweak_has_a_fallback_id`.

### 7.3 Regressionen (Parameter aus `docs/PLAN.md` und STATUS im Archiv)

```
cargo run -p fiesta-game -- --browser --class Fighter-m --client <Client> --kfm <KFM> --capture-frame 400 --exit-frame 420
cargo run -p fiesta-game -- --class Mage-f --client <Client> --capture-frame 400 --exit-frame 420
cargo run -p fiesta-game -- --map rou --screenshot screenshots/f2/rou.png --capture-frame 120 --exit-frame 130
cargo run -p mapreport -- eld
cargo run -p mapreport -- rou
cargo run -p mapreport -- urg
cargo run -p mapreport -- adl
```

Sichtbefund:Character-Browser, Klassenwechsel, Map und Portale unveraendert.
F2 ist eine Verschiebung, kein Rendering-Slice.

### 7.4 Abgabe-Protokoll

1. Build-, Test-, Sweep-, Gate-Logs.
2. Liste aller ehemaligen Konstanten mit `Authored` / `Measured` / `Fallback`
   und Quelle.
3. `grep -r TWEAK game/src crates` mit Restliste, die exakt 6.1 entspricht.
4. Bestaetigung, dass `fiesta-links` nicht an Bevy haengt.
5. Vorgeschlagener D-Eintrag: „F2: Alle authored Datalinks liegen in
   `fiesta-links`. Ein Wert ist authored, gemessen oder als Fallback mit
   stabiler ID markiert. Keine nackten Kalibrierungskonstanten in der
   Spielschicht."
