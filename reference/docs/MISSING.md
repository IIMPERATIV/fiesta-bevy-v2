# Missing and broken assets

Stand: 2026-11-29

Der NIF-Body-Sweep liegt bei 9.214 von 9.236 Dateien (99,76%).
Offen sind 7 unsupported und 15 broken. Diese Liste ist die Arbeitsliste
fuer die Reste; sie wird bei jedem Feature-Update nachgezogen.

## SHN-Parser-Fehler (4)

Aus `shndump --inventory` ueber COMPACT (2026-11-29):

- `Client/ressystem/AuctionCost.shn`: abgeschnitten, liest 240 von 242 Bytes.
- `Client/ressystem/QuestData.shn`: deklarierte Laenge 7.274.762 passt nicht
  auf die vorhandenen 2.140.480 Bytes.
- `Client/shader/ressystem/QuestData.shn`: deklarierte Laenge 0 bei
  839.178 Bytes.
- `Server/9Data/Shine/QuestData.shn`: gleiche Fehldeklaration wie Client.

473 von 477 Tabellen parsen sauber. Die vier Faelle sind Header-/Laengen-
Probleme, keine Kodierungsfehler; cp949 und big5 ergeben denselben Befund.

## Unsupported block types (7)

### Erledigt: NiCamera (war 23)
`NiCamera` wird seit `D0058` als No-Op geparst: `NiAVObject` plus
`flags u16`, sechs Frustum-Floats, `orthographic u8`, vier Viewport-Floats,
`lod_adjust f32`, `scene i32` und zwei Zaehler mit Refs. Verifiziert an
`Fighter-m\set200.nif` Block 47 (140 Bytes, naechster Block beginnt exakt
danach). Alle drei Kameras pro Set-Datei haben dieselbe Laenge. Damit laden
alle 13 Standard-Outfit-Sets plus `E_Snowman.nif` und die Effektkameras.

Zusaetzlich war der Root-Trailer variabel: `u32 num_roots` plus `num_roots`
`i32`-Refs. Die Set-Dateien haben vier Roots (`0, 47, 53, 59`), der feste
8-Byte-Check hat sie deshalb abgelehnt. Der Parser liest jetzt beide Faelle.

### NPTR_ISShader_v2 (3)

### NPTR_ISShader_v2 (3)
- `reschar\MiniHouse\KingdomC00.nif` und zwei weitere Dateien.
- Fiesta-eigener Shader-Block, kein Standard-Gamebryo. Braucht einen
  eigenen Parser oder einen Skip.

### Einzelbloecke
- `NiControllerManager` (1): `reschar\EglackMad\EglackMad.nif`.
- `NiPSysBombModifier` (1): ein Effektfile.
- `NiBlendFloatInterpolator` (1): `reschar\Helga\Helga.nif`.

## Broken (18)

Das sind Dateien, die an einem Feldlayout scheitern, nicht an einem
unbekannten Blocktyp.

Die 23 Partikel-Dateien (darunter `MaraFire.nif` und `WoodHeap1.nif`, die
zusammen 33 Karten blockierten) sind mit den Versions-Fixes aus
`DECISIONS.md` 0042 behoben. `airbubble.nif`, `light_effect.nif`,
`skeleton_monolith_blood.nif`, `tona.nif`, `MapLinkGate2.nif`,
`DarkVally_Frog.nif` und `dn01_FIRE.nif` parsen ebenfalls wieder.

### NIF 10.1.0.0 (5 von 7)
- `resmap\field\EldCem01\EnvSet.nif`
- `resmap\field\RouTemDn01\RouTempDn01_ground.nif`
- `resmap\nifs\common\MapLinkGate.nif`
- `resmap\nifs\EldCem01\treeThin.nif`
- `resmap\nifs\EldCem01\TreeThin2.nif`

Behoben: `thornOnly.nif`, `thornOnlytop.nif`.

Status: Der 10.1-Body-Pass ist teilweise drin. Empirisch haben `NiNode`,
Geometrie, Properties, `NiCollisionData` und `NiStringExtraData` je ein
zusaetzliches u32; `NiPixelData` hat ein Extra-u32 vor den Channel-Masken;
`NiKeyframeController`/`NiKeyframeData` sind als Legacy-Transform
implementiert. `thornOnly.nif` und `thornOnlytop.nif` parsen jetzt.
Noch BLOCKIERT: `EnvSet.nif` (Keyframe-Desync vor `Box`),
`RouTempDn01_ground.nif` (1 Byte), `MapLinkGate.nif` (Item-Count),
`treeThin.nif`/`TreeThin2.nif` (4 Bytes zwischen `NiTriStripsData` und
der folgenden Geometrie). Details in `docs/DECISIONS.md` 0028.

### Bekannte 8-Byte-Dateien (2)
- `reschar\Mushroom1_Snow\MUSHROOM_Snow.nif`
- `reschar\Wood7_Snow\WOOD7_Snow.nif`

### Effekte und Einzelfaelle (Rest)
- `reseffect\ArcDefCaEf1.nif`, `CleDefCaEf1.nif`, `FigDefCaEf1.nif`,
  `FireViViLEA1.nif`, `FireViViSho1.nif`, `GodenMaster_AtkSkill.nif`,
  `GodenMaster_SplSkilEnd.nif`, `GodenMaster_SplSkilStart.nif`,
  `IceCasting.nif`, `LighteningCasting.nif`, `MBookLEA1.nif` und weitere.
- `reschar\ArchMageBook\ArkMageBook.nif`
- `reschar\RunningBas\RunningBas.nif`

Die Effekte sind Skill- und Zaubereffekte. Fuer Karten und den normalen
Charakterbetrieb nicht noetig.

## Texturen und Shader

- DDS mit DXT1/3/5, extern und embedded: laeuft.
- TGA und BMP: laeuft.
- Uncompressed `NiPixelData` mit 24/32bpp und RGBA-Masken: laeuft.
- `NiSourceCubeMap`: parst, wird aber noch nicht als Cubemap gesampelt.
  Betrifft zwei Effektdateien.
- `NPTR_ISShader_v2`: drei Dateien, eigener Fiesta-Shader.
- Sky: `field_sky_00/01/03.nif` sind Domes mit 512x256-Texturen. Sie
  werden auf den Kartentarget zentriert, aus ihrer AABB auf 90.000
  Einheiten skaliert, unlit und ohne Fog gerendert. Eld und Rou zeigen
  den Himmel jetzt korrekt. Adl ist geparkt: Bei der 25.000er-Kamera
  liegt die Kamera so, dass der skalierte Dom die Karte verdeckt. Eine
  kamera-/map-spezifische Sky-Skalierung oder ein echter Depth-Sky-Pass
  bleibt offen.

### Detail-Texturen laufen, Restpunkte offen

`ElderinGround.nif` nutzt fuer die Stadt fast ueberall zwei Texture-Slots:

- Base `stadium_ground-01.dds`, Detail `stadium_dark-s02.dds` (UV-Set 1).
- Base `Elderin_cafe_001.dds`, Detail `Elderin_cafe_dark01.DDS`.
- Base `knight.DDS`, Detail `center_fountain_dark.DDS`.
- Wasser: `water_blue.dds` plus `water2_detail.dds`, `water2_glow.dds`
  und `water2_decal.dds`.

Der Renderer benutzt jetzt ein `ExtendedMaterial` mit Base-Textur auf UV0
und Detail-Textur auf ihrem eigenen UV-Set (meist UV1). Die Detail-Textur
wird im Shader multipliziert, nicht mehr vorher in eine gemeinsame Textur
gebacken. Vertex Colors werden nur benutzt, wenn
`NiVertexColorProperty.vertex_mode != 0`; Mode 0 erbt vom Root/Parent und
nimmt stattdessen die Materialfarbe.

Der Sampler folgt `TexDesc.clamp_mode` (0 = clamp, 3 = repeat). Das war
noch ein grosser Fehler: Die Stadt-UVs gehen oft weit ueber 0..1, mit
ClampToEdge wurde nur ein Rand-Texel gesampelt. Ausserdem werden NIFs
zuerst aus dem lokalen Client-Root der `.shmd` geladen (NA2016 normal),
dann erst aus `--client` (kanonisch). `APP_CULLED`-Geometrie
(`NiAVObject.flags & 0x0001`) wird uebersprungen; das entfernt die
weisse/rote `#CD`-Pane und die Winter-Props aus dem normalen Eld.

Fiesta-Shader-Maps: Wenn `base_texture` fehlt, wird jetzt die erste
`NiTexturingProperty.shader_textures`-Textur als Base benutzt. Das betrifft
besonders `castle_jungja.nif` mit `Object021`/`shadow01` (L3_D.dds plus
eld_newtexture.dds). Ohne diesen Fallback waren die beiden Bodenflaechen
weiss und haben den dunklen Sanctuary-Ground verdeckt. Die volle
Shader-Map-Komposition (AlphaBlendMapIndex, Texture1Index) ist noch eine
Naeherung mit der ersten Textur.

Vertex Colors werden als sRGB gelesen und nach Linear konvertiert. Das
verhindert das milchige Beige bei dunklen Steinen und Gras. `Water_Add.dds`
laeuft jetzt als `AlphaMode::Add`, normales Wasser weiter als Blend.

DXT1 wird jetzt selbst dekodiert, inklusive 1-Bit-Punch-Through-Alpha
(dreifarbiger Modus, Index 3 transparent). Vorher hat der `image`-Decoder
DXT1 nur als RGB8 geliefert, deshalb hatten Banner (`eld_street_flag.dds`)
und viele Blatt-Texturen schwarze Rechtecke. DXT3/DXT5 laufen weiter ueber
den DDS-Header.

Map-Animation, erste Runde: `NiGeomMorpherController`/`NiMorphData`
animiert die Strassenlampen-Fahnen (1 Morph in Eld), und
`NiTextureTransformController` animiert die Wasser-UVs in `WaterFlow.nif`
(22 Materialien). `NIF_TRACE_ANIM=1` zeigt die aktuellen Gewichte/UV-Werte.

`NiTransformController`-Node-Animationen laufen: Pferde, Hund, Ente,
AIRDOLL, MINIPIG und das Luftschiff bewegen sich. Skinnede Props werden
mit Bind-Skeleton und eigenem Mesh pro animierter Instanz ausgewertet,
starre Props bewegen ihre Entity-Transforms. `NIF_TRACE_ANIM=1` zeigt
Node-Tracks, Rigid- und Skinned-Zahlen.

Noch offen sind Partikelsysteme, `NiControllerManager`, `dark_texture`,
Wasser-Glow und -Decal auf UV2, Texture-Transforms (`has_transform`) und
die vollstaendige Shader-Map-Komposition. Das Map-Material ist standard-
maessig weiterhin `unlit`; `--lit` ist der erste Beleuchtungspass.
Dabei sind Map-Materialien diffuse-only (`reflectance=0`, `roughness=1`),
weil Fiestas Specular 0.9-1.0 und Gloss 10 sonst als weisse Schleier auf
Foliage erscheinen. Datengetriebenes Specular fuer Wasser und Metall bleibt
offen.

`sea.nif` in Rou wurde lange unsichtbar geladen: Der
`NiTransformInterpolator` hat `FLT_MAX`-Sentinels in Translation und Scale,
wenn nur Rotation animiert wird. Der Node-Fallback auf die statische
Transform behebt das fuer NA2016, TW2008 und canonical.

Die zusaetzlichen NIFs im Eld-Ordner werden von `Eld.shmd` nicht
referenziert und deshalb nicht geladen. `ElderinGround.nif` selbst enthaelt
die Hauptstadt. Von den 34 NIFs im Eld-Ordner werden 18 benutzt, 16 nicht:

`Castlewall.nif`, `Eld_CD.nif`, `Eld_ghost.nif`, `ElderinGround_w.nif`,
`ElderinGround_w_ground.nif`, `ElderinGround_w_snow.nif`, `EnvSet.nif`,
`H_AIRDOLL.nif`, `Zombie.nif`, `castle_jungja_w.nif`, `elderin_lamp01.nif`,
`horse3.nif`, `smith_w.nif`, `stadium.nif`, `streetlight1_w.nif`,
`streetlight2.nif`.

Das sind Winter-/Eventvarianten und nicht platzierte Props. Das Stadion im
NifSkope-Bild steckt in `ElderinGround.nif`, nicht in `stadium.nif`.

## Audio

- BGM: `ressound\*.mp3`, 101 Dateien, pro Map benannt (`Adl.mp3`,
  `Eld.mp3`, `Bera.mp3`, `Dungeon01.mp3` usw.).
- UI und Stimmen: `ressound\Interface`, `FemaleVoice`, `MaleVoice`,
  3.332 WAVs.
- Damage: `DamageSoundInfo.shn`; Optionen: `OptionSound.mco`.
- Map-Sound-Emitter existieren: die Roumen-Turmuhr
  (`resmap\nifs\rou\serchTowerAll.nif`, `SFX_Clock.WAV`,
  `SFX_Clock01.wav`, `SFX_GBClock01.wav`) und das Wasser im Duestern
  Durchgang 1 (`resmap\nifs\EldPriDn01\WATER_ROOM_water.nif`,
  `SFX_River01.wav`, `SFX_River02.wav`, `SFX_FlowWater.wav`,
  `SFX_Streamwater.wav`, `SFX_NearCleanWater.wav`,
  `SFX_DarkVallyWater01.wav`).
- Die 147 SHMDs haben keinen Sound-Block, und es gibt keine `.snd`-Dateien
  in den Map-Ordnern. Die Zuordnung Objekt zu Sound ist wahrscheinlich im
  Client hartkodiert oder kommt vom Server (`cObjectSound`/`cPlaySound` in
  den Server-Lua-Skripten). Das braucht einen eigenen Audio-Daten-Pass.

## Karten- und Gameplay-Luecken

- Adl: Town/Field-Layer-Split, Kamera und Minimap-Abgleich. Der Sky-Dome
  ist geparkt, weil die 25.000er-Kamera ausserhalb des skalierten Doms liegt.
- Eld: Die Haeuser rendern jetzt, seit die NIF-Node-Hierarchie aufgeloest
  wird. Der Sky-Dome laeuft. Offen: Foliage-Maskenkanten und Kamera.
- Spieler auf der Karte (M4): laeuft als Platzhalter-Capsule mit WASD,
  SHBD-Kollision, gebackener NIF-Bodenhoehe, Springen und authorisierten
  `NiCollisionData`-Volumina (`D0044` bis `D0047`). Spawn liegt auf der
  naechsten begehbaren, prop-freien SHBD-Zelle. Offen: echter
  `Fighter-m`-Charakter statt Capsule und Click-to-Move per Linksklick.
- Boden-Kollision: Layer-Abfrage verhindert das Hochziehen unter Bruecken
  (`D0048`). Offen: Innenraeume und offene Tueren, weil ein Volumen pro
  Instanz eine Tuer mitblockt. Props mit `mode=3 NOTEST` haben bewusst kein
  Volumen. Details `DECISIONS.md` 0045-0048.
- Kopf-Orientierung: geparkt in `docs/BUGS.md`.
