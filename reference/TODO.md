# TODO

Stand: 2026-11-25
Branch: `main`

Arbeitsliste fuer die Nacht. Jeder Punkt wird implementiert, mit
`cargo build`, `cargo test` und einem Headless-Lauf geprueft, dann
committet und hier abgehakt.

## Offen

- [x] **1. Map-Node-Animation (`NiTransformController`)**
  Laufzeit-Auswertung fuer Kartenprops, inklusive skinneder Props
  (Pferde, Hund, Ente, MINIPIG). Node-Hierarchie pro eindeutigem NIF
  cachen, nur animierte Instanzen aktualisieren, Test und Screenshot.
  Stand: 28 Node-Instanzen in Eld, 3 Unit-Tests gruen, Screenshots
  `screenshots/m3/Eld_anim_a.png`/`screenshots/m3/Eld_anim_b.png`, skinnede Pferde bewegen sich.

- [x] **2. Map-Manifest**
  `maps/manifest.ini` mit logischem Map-Namen, relativem SHMD-Pfad,
  Client-Root-Prioritaet, per-Datei-Overrides, Kamera und Minimap.
  `--map <name>` loest den Namen gegen das Manifest auf; direkte Pfade
  bleiben gueltig.
  Stand: als `maps/manifest.ini` umgesetzt (keine TOML-Abhaengigkeit),
  `--map eld` und `--map rou` aufloesen, 4 Manifest-Tests gruen.

- [x] **3. `mapreport`-Tool**
  Eigenes Workspace-Binary, das eine Karte oder das Manifest prueft:
  fehlende NIFs, broken NIFs, NIF-Versionen, Terrain, Prop-, Wasser-,
  Ground- und Sky-Zahlen, Dreiecksbudget, Animationsmerkmale. Exitcode
  ungleich 0 bei fehlenden Assets.
  Stand: `cargo run -p mapreport -- eld` liefert 42 Unique NIFs und
  561.316 instanzierte Dreiecke; `adl` meldet `WoodHeap1.nif` und Exit 3.
  Parser liegen im gemeinsamen `fiesta-map`-Crate.

- [x] **4. SHMD-Licht und Fog**
  `GlobalLight` und `Fog` aus der SHMD auf Ambient-, Richtungslicht und
  Distanz-Fog abbilden. Erster Pass hinter `--lit`, damit der unlit-
  Standard nicht unbemerkt regressiert; Screenshot und Messung.
  Stand: `GlobalAmbientLight`, `DirectionalLight` und exponentieller
  `DistanceFog` aus der SHMD, `--lit` opt-in. Screenshot
  `screenshots/m3/Eld_lit.png`; Release 63-68 FPS gegen 72 unlit, etwa 2 ms
  Frame-Zeit Unterschied.

- [x] **5. Rou-Terrain-Port**
  Rou ueber Manifest und Terrain-Pfad laden, Report erzeugen,
  Headless-Screenshot aufnehmen und Auffaelligkeiten dokumentieren.
  Stand: `rou_normal` (NA2016, gruen) und `rou` (canonical, Schnee).
  257x257 Terrain, 1.580 Props, 83 Unique NIFs, 592.571 Dreiecke,
  Report exit 0, Screenshot `screenshots/m3/Rou_normal_close.png`. Der
  Sky-Dome wird geladen, auf den Kartentarget zentriert und skaliert.

- [~] **6. NIF 10.1 Body-Layout, BLOCKIERT**
  Die sieben 10.1-Dateien angehen: zusaetzliche u32-Felder in
  `NiNode`/Properties pruefen, Parser fixen oder die Reste sauber als
  BLOCKIERT dokumentieren.
  Stand: Extra-u32-Tails, PixelFormat-Extra, Group-ID,
  `NiKeyframeController`/`NiKeyframeData` und XYZ-Order sind gated
  hinter `legacy_101` eingebaut. `thornOnly` und `thornOnlytop` parsen,
  9.171/9.241 Bodies (99,24%). BLOCKIERT bleiben `EnvSet` (Keyframe-
  Desync vor `Box`), `RouTempDn01_ground` (1 Byte),
  `MapLinkGate` (Item-Count), `treeThin`/`TreeThin2` (4 Bytes zwischen
  `NiTriStripsData` und Geometrie). Drei Anlaeufe, Details in
  `docs/DECISIONS.md` 0028; keine 20.0/10.2-Regression.

- [x] **7. Doku und Regressionen**
  STATUS, MISSING, DECISIONS und PERFORMANCE nachziehen; alle Tests
  gruen; keine bestehenden Regeln (Sampler, Client-Root,
  Vertex-Color-Modus, Alpha) veraendern.
  Stand: STATUS/MISSING/DECISIONS 0024-0028/MAP_PORTING/PERFORMANCE/
  README aktualisiert, 9/9 Tests gruen, `normalize_path` korrigiert.
  Eld-Regressionsshot nach den 10.1-Aenderungen sauber.

## Naechste Session

- [ ] **Bera portieren** (`bera` und `bera_normal`). Manifest-Eintrag
  liegt, 96 NIFs, 0 broken, 90 Props. Erster Terrain-Port nach Rou.
- [ ] **`MaraFire.nif` und `WoodHeap1.nif` fixen.** 33 Karten haengen
  nur an diesen zwei Dateien, danach Body-Sweep und `mapreport`-Lauf.
- [ ] **Kleinen Dungeon portieren** (ElfDn01/02 oder FireDn01/02) fuer
  Innenlicht, Portale und Fog.
- [ ] **Adl abschliessen**: Sky pro Karte oder Depth-Pass,
  Town/Field-Layer-Split.
- Vollstaendige Liste und Blocker: `docs/MAP_STATUS.md`.

## Erledigt

