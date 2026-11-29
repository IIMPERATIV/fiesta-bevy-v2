# Overnight report

Stand: 2026-11-25
Branch: `overnight`

## Nachtrag 2026-11-25 (Morgen)

- **Weisse Reflektionen in `--lit`**: Ursache war Bevy's Default-Specular
  auf Fiesta-Materialien. `NiMaterialProperty` schreibt fast ueberall
  Specular 0.9-1.0 und Gloss 10, auch auf Foliage und Hecken. Map-
  Materialien sind jetzt diffuse-only (`metallic=0`, `roughness=1`,
  `reflectance=0`). Screenshot `screenshots/m3/Eld_lit_nospec.png`.
- **Rou-Wasser fehlte**: `sea.nif` wurde geladen, aber sein
  `NiTransformInterpolator` hatte `FLT_MAX`-Sentinels in Translation und
  Scale, weil nur Rotation animiert wird. Der Node-Track kollabierte das
  Mesh. Jetzt faellt jede nicht plausible Kanal auf die statische
  Node-Transform zurueck. Screenshots `screenshots/m3/Rou_normal.png` und
  `screenshots/m3/Rou_tw2008.png`.
- **Drei Rou-Clients geprueft**: NA2016, TW2008 und canonical. Alle
  `mapreport`-Laeufe exit 0, keine fehlenden oder broken NIFs.
  NA2016: 1.580 Props/83 NIFs/592.571 Dreiecke. TW2008: 1.576/82/624.480.
  Canonical: 1.648/87/692.467. `rou_tw2008` ist als Manifest-Eintrag da.
- Tests: 10/10 gruen.

## Nachtrag 2 (Ground-Textur, Specular, Skybox)

- Rou-Ground-Bake: Hoehe folgt jetzt dem Terrain-Aspekt (quadratisch
  statt 2048x1024) und wird per `terrain_rotate_180` um 180 Grad gedreht.
  Die Bodenfeatures liegen damit wie im Minimap-Mockup.
- Specular: Foliage bleibt matte, Wasser und erkanntes Metall haben im
  Lit-Pass wieder einen restrained Specular-Anteil.
- Skybox: Fiesta-Sky-Domes werden geladen, auf den Kartentarget
  zentriert und auf 90.000 Einheiten skaliert. Eld und Rou funktionieren,
  Adl ist vorerst geparkt (Kamera ausserhalb des Doms).
- Screenshots: `screenshots/m3/Rou_rot180.png`, `screenshots/m3/Rou_sky_rot180.png`,
  `screenshots/m3/Eld_sky.png`, `screenshots/m3/Eld_lit_spec.png`.

## Ergebnis

Fuenf Punkte vollstaendig erledigt, ein Punkt teilweise erledigt und als
blockiert markiert. Dazu kommen die beiden Morgen-Fixes fuer Lit-Specular
und Rou-Wasser.

## Erledigt

### 1. Map-Node-Animation (`NiTransformController`)

- Node-Hierarchie und statische lokale Matrizen werden pro eindeutigem
  NIF einmal aufgebaut.
- `NiTransformController` wird als `NodeTrack` ausgewertet: Translation,
  Quaternion- und XYZ-Euler-Rotation, Scale, Loop ueber
  `start_time`/`stop_time`/`frequency`/`phase`.
- Skinnede Props (`horse2`, `horse4`, `dogAnd`, `duck`, `MINIPIG`) nutzen
  eine Bind-Skeleton-Auswertung und ein eigenes Mesh pro animierter
  Instanz. Starre Props bewegen nur ihre Entity-Transforms.
- Eld: 10 animierte NIF-Typen, 28 Node-Instanzen, 1 Morph und 22 UV-
  Animationen. Skinnede Pferde bewegen sich (`NIF_TRACE_ANIM=1`).
- Tests: Loop-/Interpolations-/Hierarchie-Tests in `game/src/main.rs`.

### 2. Map-Manifest

- `maps/manifest.ini` mit logischem Namen, SHMD-Pfad, Client-Root,
  Kamera-Distanz, Minimap und `prefer_client`-Overrides.
- `--map eld`, `--map adl`, `--map rou`, `--map rou_normal`,
  `--map bera` und `--map bera_normal` loesen ueber das Manifest auf.
  Direkte SHMD-Pfade bleiben gueltig.
- `%USERPROFILE%`/`$NAME`-Expansion, `MAP_MANIFEST`-Override, Suche im
  Arbeitsverzeichnis und in Elternordnern.
- Entscheidung: INI statt TOML, um keine neuen Runtime-Abhaengigkeiten
  einzufuehren (DECISIONS 0025).

### 3. `mapreport`

- Eigenes Workspace-Binary `tools/mapreport`.
- Prueft fehlende NIFs, broken NIF-Bodies, NIF-Versionen, Terrain/HTD,
  Terrain-Layer, Prop-/Wasser-/Ground-/Sky-Zahlen, Unique- und
  Instanced-Dreiecke sowie Animationsmerkmale.
- Exitcode 2 bei fehlenden Assets, 3 bei broken NIFs, 5 bei
  Manifest-/Lesefehlern.
- `mapreport eld`: Exit 0, 42 Unique NIFs, 561.316 instanzierte Dreiecke.
- `mapreport rou_normal`: Exit 0, 83 Unique NIFs, 592.571 Dreiecke.
- `mapreport adl`: Exit 3 wegen `WoodHeap1.nif`.
- SHMD-, INI/HTD- und Manifest-Parser liegen jetzt im gemeinsamen
  `crates/fiesta-map` (DECISIONS 0026).

### 4. SHMD-Licht und Fog

- `GlobalLight` und `Fog` werden hinter `--lit` auf
  `GlobalAmbientLight`, `DirectionalLight` und exponentiellen
  `DistanceFog` abgebildet.
- Der unlit-Standard bleibt unveraendert. `--lit` ist opt-in.
- Screenshot `screenshots/m3/Eld_lit.png`.
- Release: 63-68 FPS, 15.1-15.9 ms Frame, 0.70 ms CPU/GPU-Hauptpass.
  Unlit-Referenz 72 FPS / 13.9-14.5 ms; die Differenz von etwa 2 ms
  liegt im zusaetzlichen Lighting-Pfad, nicht in mehr Geometrie.

### 5. Rou-Terrain-Port

- Canonical 2016 ist die Schnee-Variante (`snow_01.dds`), NA2016 ist
  gruen (`grasst1.dds`, `L3_RE.dds`, `grass_01.dds`).
- `rou` und `rou_normal` sind getrennte Manifest-Eintraege, ebenso
  `bera`/`bera_normal`.
- Rou: 257x257 HTD, 4 Layer, 1.580 Props, 83 Unique NIFs, 592.571
  instanzierte Dreiecke, 54 Node-Instanzen, Report Exit 0.
- Screenshot `screenshots/m3/Rou_normal_close.png`.
- Sky-Dome wird auf Terrain-Maps uebersprungen, weil er als lokale Kugel
  am Kartenrand rendert; die SHMD-Hintergrundfarbe fuellt den Himmel.

### 7. Doku und Regressionen

- STATUS, MISSING, DECISIONS 0024-0028, MAP_PORTING, PERFORMANCE und
  README nachgezogen.
- Neue Tests fuer Manifest, SHMD und Terrain-INI.
- `normalize_path` entfernt jetzt auch `.\`-Praefixe korrekt.
- Bestehende Regeln (Sampler-Repeat, Client-Root, Vertex-Color-Modus,
  Alpha) wurden nicht veraendert.

## Blockiert

### 6. NIF 10.1 Body-Layout

Fortschritt: 10.1-Extra-u32-Tails fuer `NiNode`, Geometrie, Properties,
`NiCollisionData` und `NiStringExtraData`, PixelFormat-Extra, Group-ID,
`NiKeyframeController`/`NiKeyframeData` und XYZ-Order sind eingebaut,
alles gated hinter `legacy_101`.

- `thornOnly.nif`: OK
- `thornOnlytop.nif`: OK
- `EnvSet.nif`: Keyframe-Desync vor der `Box`-Geometrie
- `RouTempDn01_ground.nif`: 1 Byte zu kurz
- `MapLinkGate.nif`: implausible item count
- `treeThin.nif`: 4 Bytes zwischen `NiTriStripsData` und der naechsten
  Geometrie
- `TreeThin2.nif`: dito

Die Theorie "jedes `NiTriStripsData` hat ein Tail-u32" wurde getestet und
verworfen: Sie machte die bereits funktionierenden Thorn-Dateien mit
einem 4-Byte-Overrun kaputt. Der verbleibende Abstand ist bedingt, nicht
universal. Nach mehreren Anlaeufen gestoppt (DECISIONS 0028).

Body-Sweep danach: **9.171/9.241 (99,24%)**, 29 unsupported, 41 broken.
Vorher: 9.169, 43 broken. Keine Regression bei 20.0.0.4 oder 10.2.

## Verifikation

- `cargo build --workspace`: gruen.
- `cargo test --workspace`: 9/9 Tests gruen (3 Game/Animation,
  6 Manifest/Map-Parser).
- `nifdump --sweep-blocks`: 9.171/9.241, 29 unsupported, 41 broken.
- `mapreport eld`: Exit 0, 42 Unique NIFs, 561.316 Dreiecke.
- `mapreport rou_normal`: Exit 0, 83 Unique NIFs, 592.571 Dreiecke.
- `mapreport adl`: Exit 3, `WoodHeap1.nif` broken (bekannt).
- Eld-Screenshot nach den Parser-Aenderungen: 569 Props, 28 Node-
  Instanzen, keine neuen Parse-Fehler.
- Release-Screenshot/Perf: siehe `docs/PERFORMANCE.md`.

## Offene Fragen an dich

1. Soll `--lit` nach deiner visuellen Abnahme der Standard werden, oder
   bleibt der unlit-Pfad vorerst Default?
2. Sky: Terrain-Maps nutzen aktuell die Hintergrundfarbe. Willst du eine
   echte kamerazentrierte Skybox mit eigenem Depth-Pass, oder reicht
   die Farbe fuer die naechsten Maps?
3. Rou-Kamera: Manifest-`distance` loest aktuell den Close-up-Modus aus.
   Soll es fuer Terrain-Staedte einen separaten Overview-Default geben?
4. 10.1: Die fuenf Restdateien sind nicht kartenkritisch. Spaeter
   weiterdebuggen oder als Legacy-Ausnahme akzeptieren?
5. Naechste grosse Pipeline: Partikel, SHBD-Kollision/Spieler, volle
   Shader-Map-Komposition oder erst Adl-Layer/Minimap?
6. Minimap: Die Manifest-Pfade werden geloggt, aber noch nicht
   gerendert. Eigener UI-Pass oder erst nach der Kollision?
