# Status

Stand: 2026-11-29 (kompakt)

Repo `github.com/IIMPERATIV/fiesta-bevy`, Branch `main`, gepusht, Arbeitsbaum
sauber. Bei Non-Fast-Forward erst `git pull --rebase`, kein Force-Push.

## F0-Freeze (ab 2026-11-29)

**Alle Feature-Slices sind eingefroren**, bis C2/F0 abgenommen ist. Der
Fundament-Check ist verbindlich: `docs/PORT_ARCHITECTURE.md` und
`docs/specs/F0.md`. Grund: D0088 ist im Code nicht umgesetzt, SHMD/INI
verwerfen still, die Sweeps haben kein Exit-Gate, und `main.rs` hat 9.987
Zeilen. Commander und Worker arbeiten bis zur Abnahme **nur** an F0. Keine
parallelen M2/M4/M8/M9-Slices. Der aktuelle Stand weiter unten bleibt
Dokumentation, kein Auftrag.

## Asset-Roots (seit 2026-11-26)

```
C:\Users\Fuchs\Downloads\Fiesta\COMPACT\Client   34.994 Dateien, 5,4 GB  <- kanonisch
C:\Users\Fuchs\Downloads\Fiesta\COMPACT\Server    1.806 Dateien, 462 MB
C:\Users\Fuchs\Downloads\Fiesta\Legacy\HK 2008       12.334 Dateien      <- Archiv, Release 2008
C:\Users\Fuchs\Downloads\Fiesta\SHN EDITOR\Fusion Data Editor.exe
```

COMPACT ist die Fusion aus allen Client/Server-Versionen, `maps/manifest.ini`
zeigt jetzt auf `COMPACT/Client`. Die alten `Full Client`-, `NA2016`- und
`Fusion Data Editor v21.0.0`-Pfade existieren nicht mehr, der TW2008-Client
unter `Downloads/` schon. Client ohne `.exe`/`.dll`, Server hat noch 22.
`Client\ressystem` hat 256 SHN, `Server\9Data` 220. Details:
`docs/CLIENT_LAYOUT.md`, `docs/SHN_FORMAT.md`.

## Milestones

| Bereich | M | Umfang | Stand |
|---|---|---|---|
| Core | M0 | NIF-Header + Blocktabelle | fertig |
| Core | M1 | Statisches Mesh mit Textur | fertig |
| Maps | M3 | Terrain, Props, Kollision, Portierung | fertig, Portierung offen |
| Characters/Mobs/NPCs | M2 | Alle `reschar`-Akteure | **offen**, `Fighter-m` nur teilweise |
| Characters/Mobs/NPCs | M4 | Laufender Spieler | fertig, echter Actor; Sichtabnahme offen |
| System | M5 | SHN-Tabellen als typisierte Daten | **M5.1/M5.2/M5.3 fertig**, M5.4/M5.5 offen |
| System | M6 | Combat-Loop | offen |
| System | M7 | Inventar/Equipment | offen |
| System | M10 | Leveling/Progression | offen |
| System | M11 | Server-Logik: Spawns, Drops, Quests, Economy | offen |
| UI | M9 | HUD, Menues, Combat-Text, Post | offen |
| Audio | M8 | Soundcontainer, Ambience, SFX | fertig (M8.1-M8.3 in `main`) |

Roadmap: 12 Milestones / 64 Slices plus C1/C2, nach Bereichen gruppiert,
jeder mit Abnahmekriterium, in `docs/MILESTONES.md`. C2/F0 ist ein Gate,
kein Feature. Die IDs sind im README identisch.
Entscheidungen `docs/DECISIONS.md` (0001-0067), M2-Recherche
`docs/M2_RESEARCH.md`, SHN-Layout `docs/SHN_FORMAT.md`.

**Projektregel (D0067, 27.11.2026): Ueberall wo die Assets eine authored
Transformation oder Referenz tragen, wird dieser Datalink benutzt. Keine
eigenen Tweaks, keine kalibrierten Konstanten, keine Pro-Asset-Overrides.**
Ein Tweak ist nur zulaessig, wenn kein Datalink existiert, und muss dann als
solcher markiert sein. Gilt fuer Skin-Bind (D0039/0056), SHBD (D0043/0047)
und jetzt auch Attachments und Texturen.

Aktive Slices: M5.4 (Einheiten der SHN-Werte), M5.5 (Verdrahtung), M2.13
(FaceInfo-Varianten, HairColor), M2.14 (Skin-/Orientierungs-Ausreisser),
M3.8 (Portierung), M4.4 (echter Actor, nur Sichtabnahme). M2.4 ist fertig
(D0067). M5.1, M5.2, M5.3, M2.3, M2.4,
M2.6 und M2.12 sind fertig.

## M2: aktuelle Entscheidung

**`set200.nif` ist der Default-Body, `Fighter-m.nif` ist ein Nebenpfad
(D0068).** `ChrBasicEquip` belegt: Klasse 0-3 nutzen Set 200, Klasse 4-5
Set 1, und `Fighter-m.kfm` zeigt schon auf `set200.nif`. Wir polieren nicht
mehr am Fighter-NIF, sondern bauen den Klassen-Pfad: `--class` -> `ClassName`
-> `ChrBasicEquip` -> Set-NIF -> `HairInfo`/`FaceInfo`. Locations aus
`MapInfo`/`MapLinkPoint`. Kein Raten, keine eigenen Tweaks.

`--class Fighter-m` (auch `Archer`, `Cleric`, `Mage`, `Joker`, `Sentinel`,
je `-m`/`-f`) loest ueber `ChrCreateEquip`/`ChrBasicEquip` das Set auf:
Klassen 0-3 -> `set200.nif`, 4-5 -> `set001.nif`. Alle 12 Kombinationen
laden. Die Gesichts-Textur kommt aus der `FaceInfo`-Zeile mit `Grade 0`
und ersetzt den `1.tga`-Platzhalter der Set-Platte
(`Fighter-m` -> `fighter-m-face000.dds`, `Mage-f` -> `mage-f-face003.dds`).

`--browser` (alias `--interactive`) macht die Preview interaktiv: `1`-`6`
Klasse, `G` Geschlecht, `[` `]` Gesicht aus `FaceInfo`, `,` `.` Haar aus
`HairInfo`, `C`/`V` Haar-Farbe aus `HairColorInfo`, `Space`/`Backspace` durch
die KFM-Animationen. Ein UI-Panel und der Fenstertitel zeigen die Auswahl.
Klasse/Gesicht/Haar/Farbe loesen einen Rebuild aus, Animation nur einen
Controller-Wechsel (`D0070`). Das Default-Haar aus `HairInfo` ersetzt jetzt
auch im normalen `--class`-Pfad die eingebetteten Set-Haare (`D0069` geloest).

Review-Runde 1 (`D0071`): Animation laeuft im Browser ohne `--play`,
Backface-Culling ist fuer die Preview aus, und `HairInfo`-Zeilen deren Frisur
nur aus Set-Nodes besteht (z.B. `base_hair020`, Index 18) rendern wieder.

Review-Runde 2:
- `D0072`: Haartexturen werden ueber `_S_`/`_C_`-Praefix, fehlende Endung,
  `Common[/M|F]`, `HDetail` und einen `reschar`-Texturindex aufgeloest. Drei
  Zeilen (40/46/54) nehmen die Textur aus ihrer `HairInfo`-Spalte, weil die
  NIF-Namen (`Hair020.dds`, `elf-f-hair.tga`) nicht im Archiv liegen.
- `D0073`: Klasse/Geschlecht laden das KFM des Zielordners. Vorher pose das
  erste `--kfm` auch die Frauen (extent 58,36 statt 53,88), was wie eine
  Groessenänderung aussah. Groessen stehen in den NIF-Bounds, nicht in SHN.
- `D0074`: `FaceInfo` `FM` 1/2 waehlt `Face001/002.nif` und blendet die
  `1.tga`-Platte aus; `FT` liefert die Textur. `EyeShape` (Blink-Lid) bleibt
  verborgen, bis ein Flip-/Visibility-Controller existiert.
- `D0075`: `HairColorInfo` liefert 1x1-Dye-Texturen (`01detail`..`36detail`),
  angewendet als `base * detail * 2` auf den Detail-Slot der Haare. `None`
  haelt das authored `25detail` (dunkel), `C`/`V` waehlen die 36 Farben.
- `D0076`: UI-Panel statt nur Titelzeile.
- `D0077`: Blink. `EyeShape` (geschlossenes Lid) wird gerendert, aber nur
  wenn der aktive KF eine `NiVisController`-Spur dafuer hat; eigene
  `EyeShapeNNN.dds` statt der `FT`-Gesichtstextur. Stand-KFs haben keine
  Spur, deshalb laeuft der authored Lidschluss (67 ms aus einem NPC-Idle)
  als markierter Fallback alle 4 s. `NIF_BLINK_HOLD=1` haelt das Lid fuer
  Screenshots offen.
- `D0078`: `NiSpotLight` in 20.0.0.4 hat nur Cutoff und Exponent; das innere
  Spot-Angle gibt es erst spaeter. Damit parst `LoginBackground.nif`
  vollstaendig (1.999 Bloecke, 186 Parts, 151 Node-Tracks).
- `D0079`: `--menu` Launcher mit START-Button, Kartenliste und `F1` zurueck
  ins Menue. `LoginBackground.nif` laedt hinter `MENU_SCENE=1` ueber den
  Map-NIF-Builder; die Kamera-Rig-Achse (Block 25/310/311) ist noch offen,
  Default bleibt das dunkle Panel.
- `D0080`: Blink-Rampe (0.12 s zu, 0.067 s authored Hold, 0.18 s auf) und
  jeder zweite Blink 0.30 s geschlossen. `NIF_BLINK_AT` friert die Uhr ein.
- `D0081`: Kamera-Achse gegen die stationaere 2008er Szene kalibriert (-Y),
  `MENU_CAM_AXIS` haelt die Alternativen pruefbar.
- `D0082`: Login-Intro. RGBA-Texturen (`pixel_format=1`), Billboards mit
  Alpha, und das `NiLookAtInterpolator`-Rig (Schiene + Ziel 311) spielen die
  Fahrt von den Wolken zum Tempel. `MENU_SCENE_TIME` friert ein.
- `D0083`: Controller-Flags `0x000c` = Clamp. `cycle_controller_time`
  verhindert die wiederholte Kamerawank; Schiene und Target enden gemeinsam
  bei 10.1 s. `nifdump` zeigt Flags und Keys.
- `D0084`: Generische Menue-Animation (Morph/UV ueber `MapAnimations`),
  Doppelklick auf die exe oeffnet das Menue, Client-Root aus dem Manifest.
  `docs/MENU_SCENES.md` ist die Referenz fuer spaetere Szenen.
- `D0085`: Ein Prozess. `AppMode` (Menu/Loading/Map/Character) mit
  `OnEnter`/`OnExit`, Ladebildschirm, `F1` zurueck ins Menue. `MENU_AUTO_MAP`,
  `MENU_AUTO_START`, `MENU_AUTO_F1` sind Headless-Test-Hooks.
- `D0086`: Partikel-Pipeline (`particles.rs`): BoxEmitter, Gravity,
  Grow/Fade, Colour; Camera-facing Quads in einem Dynamic-Mesh. Generisches
  `NiLookAtInterpolator`-Rig (nicht mehr Node 25 hartkodiert) und
  `NiAlphaController` ueber `MapAnimations.alphas`. Audit der 46 resmenu-NIFs
  in `docs/MENU_SCENES.md`.
- Offen (M9): `NiFlipController`, `NiMultiTargetTransformController`,
  `NiBoolTimelineInterpolator`, `NiPathInterpolator`, MeshEmitter/Drag/
  Collider/Spawn-Rate, NIF-Lichte, Skinning in Menues, UI-NIF-Platzierung,
  Szenen-Flow account -> charselect -> charcreate.

Offen: `EyeShape`-Blink, echte Haar-Detailtexturen jenseits der 1x1-Farben,
und der Rest der M2/M5-Liste (Face-Orientierung, Skin-Ausreisser usw.).

`reschar` = 18.897 Dateien, 796 Ordner, 3.738 NIF, 8.833 KF, 790 KFM.
751/796 Ordner haben die kanonische Form `1 NIF + 1 KFM + KFs`.

**Entschieden (D0056):** Datenbind ist jetzt der einzige Pfad, `bone_world *
NiSkinData.bone_transform`. Der Legacy-Skeleton-Bind und der A/B-Schalter
`NIF_DATA_BIND` sind entfernt. Die Animationen bleiben damit stabil, genau
wie bei den Map-Props (D0039). Zusaetzlich rendert der Preview nur noch die
aktive LOD-Gruppe des `NiBoneLODController`: vorher lagen drei LOD-Stufen
uebereinander, daher die doppelten Teile und Innenseiten (3 Parts / 1212
Tris statt 9 / 2341).

**Material (D0057):** `alpha_mode_for()` liest die `NiAlphaProperty` des NIF
(Blend / Add / `Mask(threshold)` / Opaque) statt pauschal `Blend`. Bei
`Fighter-m` ist Blending aus und Alpha-Test bei 30 an, deshalb waren die
dunklen Texel mit niedrigem Alpha als "Schal" auf der Brust sichtbar. Dazu
Backface-Culling im Preview und in `add_attachment`. Der NifSkope-Vergleich
ist jetzt sauber.

Screenshots fuer den Preview brauchen `--capture-frame 400 --exit-frame 420`.
Bei 120 sind die neun Meshes plus DDS-Upload noch nicht im Render-World und
das Bild ist nur die Clear-Colour (`D0055`). Maps reichen mit ~120.

```
cargo run -p fiesta-game -- --nif "...\COMPACT\Client\reschar\Fighter-m\Fighter-m.nif" --kfm "...\Fighter-m\Fighter-m.kfm" --event-code 101010 --screenshot X.png --capture-frame 400 --exit-frame 420
```

`--kfm` laedt das Manifest, `--event-code` waehlt die Animation (z.B.
101010 Stand, 201020 Laufen, 805009 Tanz), `--kf` bleibt als Override.
`nifdump --kfm <datei>` listet alle Animationen, `--sweep-kfm <client>`
prueft alle 964 Manifeste (`D0059`).

`--combo 301010,302010,303010` spielt eine Angriffskette, `--return-code`
setzt die Stand-Rückkehr (Default 101010). `--play` ist nötig, sonst steht
die Startpose. Der Controller blended laut `kind`/`duration` und feuert
TextKey-Nachfolger (`D0060`).

`--hair base_hair01` oder `--hair "Wolf Cut"` loest die Haarteile ueber
`HairInfo` auf (`D0064`). `--head Face001.nif` laedt den Face-Slot. Beide
haengen nicht mehr direkt an `Bip01 Head`, sondern an den authored
`FaceLink` / `HairLink`-Matrizen aus `set200.nif`: `worlds[bone] * link_local`
(`D0067`). Kein Flip, kein Lift, keine Kalibrierung. `--rig-set <pfad>`
uebersteuert das Set (Default `set200.nif`, Fallback `set001.nif`).
Attachment-Texturen werden ueber ihren Dateinamen gegen die eingebetteten
`NiPixelData` desselben Sets aufgeloest, nicht gegen eine SHN-Konstante.

Im Preview-Fenster: RMB-Ziehen dreht, Mausrad zoomt, `H` wechselt Kopf-/
Koerperfokus, `R` setzt zurueck, `Esc` beendet. `--yaw` setzt den
Startwinkel (Radiant), `--debug` gibt Link-Matrizen und Bounds aus.

`--actor Slime` loest den Akteur ueber `MobViewInfo.FileName` auf, laedt
NIF und KFM und startet bevorzugt eine Idle/Stand-Animation (`D0065`).
Getestet: Slime und Phino korrekt, `MushRoom` NaN-Bounds, `HungryWolf`
180 Grad gedreht (`M2.14`).

`--action sit|stand|PenaltyStand1` spielt eine Aktion aus `ActionViewInfo`
(105 Eintraege). `nAfterCode` wird zum Hold-Loop, TextKey-Nachfolger gelten
nur, wenn die Animation nicht selbst der Return-Ziel ist (`D0063`).

Offen: M5.4 (Einheiten der SHN-Werte), M5.5 (Verdrahtung), M2.13
(FaceInfo FM/FT-Varianten und HairColor-Tinting aus Charakterdaten), M2.14
(Skin-/Orientierungs-Ausreisser), echter Fighter statt Kapsel. Die Set-Auswahl
soll spaeter aus `ChrBasicEquip` kommen statt aus dem Dateinamen-Default.
Graue Haare sind kein Texturfehler: `elf-f-hair000.dds` ist eine graue
Basistextur, die Farbe kommt aus `HairColor` (`D0067`).

## SHN / M5

`fiesta-shn` ist gebaut (`D0061`): 32-Byte-Header, rollende XOR-Entschluesslung,
typisierte Spalten und Rows. Sweep ueber COMPACT: **475/479 Dateien (99,2 %)**,
357 Tabellen, 229.986 Rows, 3.219 Spalten. `shndump --sweep/--tables/<datei>`
ist das CLI. Codepages: CP949 (2016) und Big5 (HK 2008) ueber `encoding_rs`,
`shndump --encoding big5` und `--shn-encoding` im Spiel. COMPACT `MobInfo`
hat 0 Ersatzzeichen und 47 Hangul-Codepoints, HK 2008 mit Big5 3.113
Han-Zeichen (`D0062`). Referenz `github.com/skeleten/SHN-Editor` (MIT), Details in
`docs/SHN_FORMAT.md`. `Fusion Data Editor 21.0.0` zeigt dieselben Daten.

`ShnGameData` laedt beim Start 15 Tabellen aus `--shn-root` (Default
`<client>/ressystem`). `--debug` loggt `MapInfo.RegenX/Y`, `Sight` und
`MobInfo.WalkSpeed/RunSpeed/AbsoluteSize`. `--shn-spawn` setzt das Kameraziel
opt-in auf den authorisierten Spawn (Rou: 5323/4501 -> Bevy 5323/-4501).
Die Konstanten aus M4.3 bleiben unangetastet: die Einheit von
`AbsoluteSize=200` bzw. `WalkSpeed=30` ist nicht belegt (`D0061`).
Offen: M5.4 (Kalibrierung), M5.5 (Verdrahtung).

Wichtige Tabellen: `MobInfo` (2878 Mobs, `InxName` = `reschar`-Ordner),
`MobViewInfo` (**`FileName` = Modellschluessel**, 2388/2878 != `InxName`),
`NPCViewInfo` (565 NPCs, Equipment-Slots), `HairInfo`, `FaceInfo`,
`ClassName` (`Fig` erklaert das `Fig-m_`-KF-Praefix), `ChrBasicEquip`
(200/1 = `set200.nif`/`set001.nif`), `ActionViewInfo`, `MapInfo` (138 Maps
mit `RegenX/Y`), `TownPortal`, `MapLinkPoint` (16851 Kanten).

Authored Values statt Screenshot-Raten: `Size` 1000, `AbsoluteSize` 200,
`WalkSpeed` 20-50, `RunSpeed` 95-115, `Sight` 1600.

## M3/M4 Stand (kurz)

- SHBD: `load_shbd`, 1 Byte/Zelle, 8 Bit horizontal, Bit 1 = blocked, Zeilen
  bottom-up (`D0043`). `mapreport` meldet `collision:`.
- Bodenhoehe: `max(HTD, gebackenes GroundObject-Raster)` mit
  `height_at_below`-Layer (`D0046`, `D0048`).
- Hindernisse: SHBD autoritaer wo sie sperrt, `NiCollisionData`-Volumina auf
  walkable Bits, AABB nur als Fallback (`D0047`).
- Spieler: 1 m = 45,5 Einheiten, Kollision 77 E hoch / 16 Radius, Transform
  am Fusspunkt, `WALK_SPEED` 170. Kamerarelatives WASD, Orbit-Kamera,
  echtes Springen (`D0044`-`D0051`).
- Actor (M4.4): Klassen-Set aus `ChrBasicEquip` (`Fighter-m` -> `set200.nif`)
  plus Default-Haar/Gesicht, Data-Bind, `CHARACTER_SCALE` 1,66, Foot-Gap 0.
  Locomotion aus dem Klassen-KFM: Stand = erster `norstd`-Eintrag, Walk =
  `stand + 100000` (alle 12 Klassen gemessen). Visual 92 E mit Haar gegen
  77 Kollision, bis M5.4 bewusst eingefroren (`D0088`).
- NIF-Bodies: 9.214/9.236 (99,76 %), 7 unsupported / 15 broken.

## Befehle

```
cargo run -p fiesta-game -- --map <name> [--lit --fog 1.5 --shadows --distance 12000 --map-time 6.4]
cargo run -p fiesta-game -- --map rou --screenshot X.png --capture-frame 120 --exit-frame 130
cargo run -p fiesta-game -- --nif <nif> --client <client> --screenshot X.png --capture-frame 400 --exit-frame 420
cargo run -p fiesta-game -- --nif <nif> --kfm <kfm> --event-code <code> --screenshot X.png --capture-frame 400 --exit-frame 420
cargo run -p fiesta-game -- --nif <nif> --kfm <kfm> --combo <c1,c2,c3> --return-code 101010 --play --exit-frame 900
cargo run -p fiesta-game -- --nif <nif> --kfm <kfm> --action sit --play --exit-frame 700
cargo run -p fiesta-game -- --map rou --shn-spawn --debug --exit-frame 3
nifdump --kfm <kfm> / --sweep-kfm <client>
shndump --sweep <client> / --tables <client> / <datei.shn> [--encoding cp949|big5]
mapreport <name>
nifdump --parse / --sweep / --sweep-blocks <client>
cargo test -q --workspace
```

`--client` fuer den Root, Default aus `maps/manifest.ini`. Maps sind ab
`--capture-frame 120` fertig, NIF-Previews brauchen ~400 (`D0055`).
`F` = Freefly, Rechtsklick = Orbit drehen, Mausrad = Zoom. Debug-Flags:
`NIF_TRACE_WALKABLE`, `NIF_TRACE_VOLUMES`, `NIF_TRACE_COLLIDERS`,
`NIF_TRACE_PARTS`, `NIF_SKIP_WALKABLE`, `NIF_SKIN_CHECK`, `NIF_ONLY`,
`NIF_AUDIT_PLACEMENTS`.

## Offen

- M2: Datenbind visuell abnehmen, KFM, Attachments (Kopf-Orientierung und
  Attachment-Links sind mit D0067 erledigt).
- M4: Sichtabnahme des echten Actors (D0088), Click-to-Move, Innenraeume/Tueren.
- M5: Einheiten belegen und Konstanten kalibrieren, Tabellen in M2/M4/M6
  verdrahten.
- Maps: 145 offen, Adl-Sky/Layer-Split, Foliage-Maskenkanten,
  Partikel-Rendering, 10.1-NIF-Reste.
- Repo: alte Commit-Nachrichten enthalten noch einen Namen, bleiben bewusst
  unveraendert (kein History-Rewrite). Neue Commits sind sauber.
