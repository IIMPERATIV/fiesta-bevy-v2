# Fiesta quirks

Stand: 2026-11-25

Schnelle Verdachtsliste für den nächsten NIF- oder Map-Bug. Jede Zeile
nennt das Symptom und die Regel. Die Begründung steht in
`docs/DECISIONS.md`; `D0020` meint Abschnitt 0020.

## Schnelldiagnose

| Symptom | Erste Ursache | Regel |
|---|---|---|
| Große Flächen sind einfarbig | Sampler klemmt | `TexDesc.clamp_mode` nutzen, 3 ist Wrap (`D0020`) |
| Weiße oder rote Flächen im Bild | Verstecktes Paneel | `flags & 0x0001` (`APP_CULLED`) skippen (`D0020`) |
| Weiße Flecken auf dem Boden | Base-Textur fehlt | `base_texture = -1`, erste Shader-Textur als Fallback (`D0021`) |
| Schwarze Rechtecke an Bannern oder Foliage | DXT1-Alpha verloren | DXT1 selbst dekodieren (`D0022`) |
| Falsche Props oder Weihnachtsdeko | Falscher Client-Root | Lokaler Root der SHMD zuerst (`D0020`) |
| Terrain fehlt komplett | INI nicht lesbar | INI ist CP949, lossy lesen (`D0010`) |
| Terrain gestaucht oder verschoben | Bake-Orientierung | Bake folgt dem Aspekt, Rou um 180 Grad (`D0030`) |
| Terrain wird abgeschnitten | Far Plane zu klein | Map-Kamera auf 100.000 (`D0010`) |
| Terrain ist im Lit-Pass schwarz | Normalen zeigen nach unten | `dx cross dy` in `build_terrain`, Test `terrain_normals_point_up` (`D0031`) |
| Terrain schneidet Gebaeude | HTD-Mesh liegt ueber der authored Ground-NIF | Cutout/Height-Maske unter der Ground-NIF, kein globaler Offset (`D0040`) |
| Weiße Punkte über Rou | Sterne der Skybox, kein Schnee | `field_sky_01.nif` / `starsSmall512.dds`, bewusst behalten (`D0031`) |
| Himmel fehlt oder verdeckt die Karte | Dome-Skalierung | Dom auf Kartentarget und 90.000 Radius (`D0030`) |
| Weißer Schleier im Lit-Pass | Fiesta-Specular | Map-Materialien diffuse-only, Specular nur Wasser und Metall (`D0029`, `D0030`) |
| Meer ist unsichtbar | `FLT_MAX`-Sentinels | Ungültige Transform-Kanäle auf statische Node-Transform zurückfallen lassen (`D0029`) |
| Props stehen an falschen Stellen | Node-Hierarchie ignoriert | `parent_world` der Nodes akkumulieren (`D0017`) |
| NIF wirkt animiert, steht aber still | Controller-Count falsch gelesen | `NiTransformCtl`/`NiTransformController` und `xyz`-Keys pruefen (`D0032`) |
| Skinnede Map-Props spiken | `geometry_world` statt `geometry_world * NiSkinData.root` | Skin-Offset = `G * root`, Entity nur Map-Transform (`D0036`) |
| Tiere spiken oder Kopf meterlang | `bind_world^-1` statt `NiSkinData`-Bone-Transform | Gespeicherte Bone-Transform als Inverse-Bind nutzen (`D0039`) |
| Erste Sekunden sind schwarz | Pipeline kompiliert | Capture erst nach warmup, `--capture-frame` explizit setzen (`D0007`, `D0018`); NIF-Preview braucht ~400 statt 120 (`D0055`) |
| Charakter wirkt durchsichtig, dunkle "Schal"-Flecken | `NiAlphaProperty` hat Blending aus und Alpha-Test an | `alpha_mode_for()` statt pauschal `Blend`, plus Backface-Culling (`D0057`) |
| Doppelte Teile / Innenseiten am Charakter | Drei LOD-Gruppen gleichzeitig gerendert | Aktive Gruppe des `NiBoneLODController` (`D0056`) |
| Fenster schließt sich nach ~18 s | Screenshot-Guard | Kein Default mehr, `--exit-frame` nur wenn gewollt |
| Bodenmasken liegen auf der falschen Hälfte | Masken sind geflippt | `mask_x = width - 1 - cell_x` (`D0010`) |

## NIF-Container

| Quirk | Regel |
|---|---|
| Jede Datei endet mit `01 00 00 00 00 00 00 00` | 8-Byte-Trailer überspringen (`D0006`) |
| Header hat keine String- und keine Block-Size-Tabelle | Nicht nach nif.xml raten (`D0004`) |
| `NiSkinPartition` speichert `Has Faces` | Byte trotzdem lesen (`D0006`) |
| `NiPixelData` `Num Pixels` ist die Gesamtbytezahl | Payload ist `Num Pixels * Num Faces` (`D0006`) |
| Quadratic- und TBC-Keys haben Extra-Floats | Vor dem nächsten Key lesen (`D0006`) |
| 10.1 hat Extra-`u32` nach vielen Blöcken | Nur mit `legacy_101` lesen (`D0028`) |
| 10.1 `NiPixelData` hat ein Extra-`u32` | Zwischen Pixelformat und Masken (`D0028`) |
| 10.1 `NiKeyframeController` zeigt direkt auf `NiKeyframeData` | Plus Rotationsordnung (`D0028`) |
| `NiTriStripsData`-Lücke ist nicht universal | Keinen Tail erzwingen, das brach `thornOnly` (`D0028`) |
| `NiCamera` geparst, `NPTR_ISShader_v2` weiter offen | No-Op seit `D0058`, alle Set-NIFs laden |
| NIF-Trailer hat mehrere Roots | `u32 num_roots` plus `num_roots` `i32`-Refs; Set-Dateien haben vier (`0, 47, 53, 59`), ein fester 8-Byte-Footer lehnt sie ab (`D0058`) |
| `kfm.xml` reicht fuer Fiesta-KFM nicht | `Num TextKeyPairs` hat `nk` 8-Byte-Paare (`i32` Code, `f32` Zeit), `IntermediateAnim` hat zwei SizedStrings (`end`, `start`), 1.2.4b hat kein `Unknown Byte` und ein `Name`-Feld (`D0059`) |
| `set*.nif` sind Outfit-Slots | `set200.nif` = Base Body (1,1 MB), die ~33 anderen Sets (250-400 KB) tauschen Torso/Arme, Beine/Hüfte, Füße und Kopf; `Haduri01/02/03` sind statische Preview-Kameras, nicht die Spielkamera (`D0058`, `D0059`) |
| KFM-Transitions sind eine NxN-Matrix | Jede Animation hat genau eine Transition zu jeder anderen; `kind=5` = harter Schnitt, sonst Blend über `duration` (0,05-0,3 s). TextKeys mit Zeit -1,0 feuern Nachfolge-Codes, z.B. `KnockBackA1` -> `5` = `A2` (`D0060`) |
| 10.1-Reste: `EnvSet`, `RouTempDn01_ground`, `MapLinkGate`, `treeThin`, `TreeThin2` | Bekannt blockiert, nicht erneut blind raten (`docs/MISSING.md`) |
| `nifdump` kuerzte Controller-Namen ab | `NiTransformCtl` ist `NiTransformController`. Seit dem Fix werden volle Namen gedruckt (`D0032`) |
| `NiTransformData quat=0` heisst nicht statisch | `type=4` speichert XYZ-Rotationen in `xyz_rotations`, siehe `xyz=(a,b,c)` (`D0032`) |

## Transformationen und Skinning

| Quirk | Regel |
|---|---|
| `Matrix33` ist effektiv row-major | Vor `Quat::from_mat3` transponieren (`D0008`) |
| Quaternion ist `(w, x, y, z)` | Bevy will `(x, y, z, w)` (`D0008`) |
| Fiesta ist Z-up | Einmal `(x, z, -y)` beim Mesh-Bau (`D0007`) |
| UVs passen direkt | Kein V-Flip (`D0007`) |
| Nodes tragen Welt-Translationen | `NiNode`, Billboard, LOD und SortAdjust ab Block 0 laufen (`D0017`) |
| Geometrie-`av` wird schon im Mesh gebacken | Nicht zusätzlich auf die Entity legen (`D0017`) |
| LOD-Kinder heißen `_02` bis `_00` | Das letzte Kind ist die hohe Stufe (`D0009`) |
| Bind Pose muss Identity ergeben | `animated_world * inverse_bind_world`, Toleranz 4e-6 (`D0008`) |
| KF mischt zwei Interpolatortypen | `NiTransformInterpolator` und `NiBSplineCompTransformInterpolator` (`D0008`) |
| B-Spline-Kanäle sind point-major | `offset + compact / 32767 * half_range` (`D0008`) |
| SHN-Typen 10 und 29 fehlen im Editor | Typ 10 = 4-Byte `u32`, Typ 29 = 8-Byte `u64`; Typ 26 ist ein festes Feld, kein C-String. Texttabellen haengen einen rohen Textpool an (`D0061`) |
| SHN sind CP949 / Big5 | `fiesta-shn` nutzt lossy UTF-8, ASCII-Keys stimmen, koreanische Namen noch nicht (`M5.2`, `D0061`) |
| KFM ist ein separates Format | KF und KFM laufen beide. Rou nutzt kein KF oder KFM |
| Kopf und Face sitzen falsch | Kopf-Basis bauen, dann 90 Grad X um den Kopf-Ursprung (`D0009`) |
| Face zeigt auf `1.tga` | Auf `fighter-m-face000.dds` mappen (`D0009`) |
| `Hair000_Top_L` ist nur ein Schleier | Volles Haar braucht das Front/Top/Bottom-Set (`D0009`) |

## Texturen und Materialien

| Quirk | Regel |
|---|---|
| `clamp_mode = 3` heißt Wrap | 0..3 auf Bevy-Adressmodi abbilden (`D0020`) |
| Map-Texturen sind meist eingebettet | `NiPixelData` lesen, nicht nur externe Pfade (`D0010`) |
| DXT1 kann 1-Bit-Alpha haben | Selbst dekodieren, `image` liefert nur RGB8 (`D0022`) |
| DXT3 und DXT5 | Über minimalen DDS-Header und `image` (`D0010`) |
| `NiAlphaProperty` Bit 0 ist Blend, Bit 9 ist Test | Schwelle ist Byte geteilt durch 255 (`D0015`) |
| Wasser nutzt `0x120D` oder `0x100D` | `AlphaMode::Blend` (`D0015`) |
| Foliage nutzt `0x1AEC`, Schwelle 200 | `AlphaMode::Mask(0.78)` (`D0015`) |
| Source und Destination sind ONE | `AlphaMode::Add`, gilt für `Water_Add.dds` (`D0021`) |
| `NiMaterialProperty.alpha` zählt | In die Base-Farbe multiplizieren, Wasser nutzt 0.7 (`D0015`) |
| Vertex Colors sind sRGB-Bytes | Nach linear konvertieren, Alpha bleibt linear (`D0021`) |
| `vertex_mode` wird geerbt | 0 nutzt Materialfarbe, 2 nutzt Vertex Colors (`D0020`) |
| Base-Textur fehlt, Shader-Maps da | Erste Shader-Textur als Base, volle Komposition offen (`D0021`) |
| Detail-Textur liegt auf UV1 | Eigenes `ExtendedMaterial`, `in.uv_b` (`D0019`) |
| Textur oder Vertex Colors vorhanden | Base-Farbe weiß, Materialdiffuse ignorieren (`D0018`) |
| Weder Textur noch Vertex Colors | Erst dann Materialdiffuse nehmen (`D0018`) |
| Fiesta schreibt Specular 0.9 bis 1.0 und Gloss 10 überall | Lit diffuse-only. Wasser und Metall bekommen Reflectance/Roughness 0.50/0.18 und 0.55/0.35 (`D0029`, `D0030`) |
| Metall wird heuristisch erkannt | Material- oder Texturname enthält metal, iron, steel, gold, silver, bronze, copper, brass, armor, sword, shield, chain, anvil, cannon, gear, pipe, rail, lock oder coin (`D0030`) |
| Sky-Textur ist uncompressed Format 0, 24bpp | Als RGB dekodieren (`D0015`) |

## Karten und Terrain

| Quirk | Regel |
|---|---|
| SHMD ist Text | `Sky`, `Water`, `GroundObject`, dann Light, Fog, Background, Frustum, Props (`D0010`) |
| Prop-Block ist `path count` plus Zeilen | Acht Floats: Position, Quaternion `xyzw`, uniformer Scale (`D0010`) |
| Terrain-INI ist CP949 | Lossy lesen, sonst baut das Terrain still nicht (`D0010`) |
| HTD ist `u32` Count plus `f32` Höhen | Count ist `width * height` (`D0010`) |
| Layer-Masken sind X-geflippt | `mask_x = width - 1 - cell_x` (`D0010`) |
| Bake-Größe war fest 2048x1024 | Folgt jetzt dem Aspekt, Rou ist quadratisch (`D0030`) |
| Rou braucht 180 Grad | `terrain_rotate_180 = true` im Manifest (`D0030`) |
| Map-Client-Root ist nicht `--client` | Lokaler `resmap`-Root zuerst, `--client` als Fallback (`D0020`) |
| `sanctuary.nif` braucht eine Ausnahme | Immer canonical, beide Dateien sind byte-identisch (`D0020`) |
| Kamera landet in einer Tür | Target ist der Durchschnitt aller Props (`D0010`) |
| Normales Eld | NA2016 Base Client, canonical ist Weihnachten (`D0011`) |
| Rou-Varianten | NA2016 grün, TW2008 eigene Layer, canonical Winter (`D0027`) |
| Layerzahl variiert | Adl 10, Rou 4. Aus der INI lesen, nicht hartkodieren |
| NIFs im Map-Ordner sind nicht automatisch Szene | Nur SHMD-Referenzen laden. Eld laedt die Stadt aus `ElderinGround.nif`, nicht `stadium.nif` (`D0019`) |
| SHBD-Kollision | 1 Byte pro Zelle, 8 Bits horizontal, Bit=1 gesperrt; Zeilen bottom-up wie HTD (`D0043`) |
| Prop-Kollision | SHBD autoritaer wo gesperrt; authorisierte `NiCollisionData`-Volumina auf walkable Bits, AABB nur als Fallback. Billboard-Glows bekommen gar keinen Collider (`D0047`) |
| Spieler-Massstab | 1 m = 45,5 Einheiten, Spieler 77 E hoch / 16 Radius, Visual = Kollision. Transform = Fusspunkt, Visual als Child mit `foot gap = 0` (`D0048` bis `D0051`) |
| `mapreport` Exitcodes | 2 fehlende Assets, 3 kaputte NIF-Bodies, 5 Karte oder Manifest nicht lesbar |

## Animation

| Quirk | Regel |
|---|---|
| Kartenanimation läuft mit `elapsed_secs` | `--map-time` friert sie für reproduzierbare Screenshots ein |
| Tracks loopen | `start_time`, `stop_time`, `frequency` und `phase` beachten |
| Morph-Gewichte | Summe ist normalerweise 1, Positionen werden pro Frame geschrieben |
| Morph-Normalen | Bleiben auf der Basis, nur Positionen werden geschrieben. Im Lit-Pass im Blick behalten (`D0023`) |
| UV-Operationen | 0/1 Translate, 2 Rotate, 3/4 Scale (`D0023`) |
| Node-Animation wird pro NIF gecacht | Nur animierte Instanzen zahlen dafür (`D0024`) |
| Node-Tracks koennen Quaternion oder XYZ sein | `rou_lighthouse` nutzt XYZ, `rou_ground` acht Tracks inklusive 93 Translationskeys (`D0032`) |
| Skinnende Props teilen kein Mesh | Pro Instanz klonen, sonst kämpfen alle um dieselben Vertices (`D0024`) |
| Euler-Rotation Typ 4 | Als XYZ angenommen. Wenn ein Prop um die falsche Achse dreht, hier zuerst schauen (`D0024`) |
| Partikel werden gelesen, aber nicht gerendert | Blöcke bleiben für später erhalten (`D0016`) |
| Keine gescannte Map nutzt `NiControllerManager` | Nicht vorzeitig implementieren (`docs/MAP_PORTING.md`) |

## Werkzeuge

| Befehl oder Variable | Wirkung |
|---|---|
| `--map <name>` | Löst über `maps/manifest.ini` auf, direkte SHMD-Pfade bleiben gültig |
| `--list-maps` | Listet die Manifest-Karten und beendet das Programm |
| `--pick` | Startet die nummerierte Kartenauswahl im Terminal |
| `--distance <n>` | Nahaufnahme, Screenshot bekommt `_close` |
| `--target x,y,z` | Setzt das Kamera-Ziel fuer Debug-Aufnahmen |
| `--eye x,y,z` | Setzt die Kamera-Position direkt, Blick geht auf `--target` |
| `--lit` | SHMD-Ambient, warme Sonne und Fog, sonst unlit |
| `--sun x,y,z` | Setzt die Sonnenrichtung, wird normalisiert |
| Pfeiltasten | Drehen die Sonne im laufenden Spiel, loggen x/y/z |
| `F` | Schaltet die Freefly-Kamera um |
| `--fog <scale>` | Multipliziert die Fog-Dichte, Default 1.0 |
| `--shadows` | Dynamische Sonnenschatten, standardmäßig aus |
| `--map-time <s>` | Friert die Kartenanimation auf diese Zeit |
| `--screenshot <pfad>` | Überschreibt das Ziel, Default ist `screenshots/m3/<Map>.png` |
| `--capture-frame` und `--exit-frame` | Frame für Screenshot und Programmende, ohne Angabe läuft das Programm weiter |
| `NIF_TRACE_ANIM=1` | Loggt Morph, UV und Node-Transforms einmal pro Sekunde |
| `NIF_SKIN_CHECK=1` | Bind-Varianten-Tabelle und t=2-Knochenabweichung |
| `NIF_TRACE_BOUNDS=1` | Loggt Bounds der skinned Geometrie |
| `NIF_TRACE_SKIN=1` | Loggt skinned vs. Base-Bounds pro Teil plus Knochen mit non-finiter oder extremer Skin-Matrix |
| `NIF_AUDIT_PLACEMENTS=1` | Loggt pro Prop Ursprung, Bounds und Boden-Delta fuer den Platzierungs-Audit |
| `NIF_TRACE_NODES=1` | Loggt animierte Node-Locals und -Worlds |
| `NIF_TRACE_INSTANCES=1` | Loggt Prop-Instanzen mit Mesh, Skin und Parent |
| `NIF_TRACE_WEIGHTS=1` | Loggt Weight-Abdeckung pro Skin |
| `NIF_TRACE_SANCTUARY=1` | Loggt den Sanctuary-Pfad in Eld |
| `NIF_ONLY=<substr>` | Rendert nur Props, deren Pfad den Text enthält |
| `NIF_SKIP_WATER` | Lässt die Wasserliste weg |
| `NIF_SKIP_ELDERIN` | Lässt `elderinground.nif` weg |
| `NIF_SKIP_HORSE1` | Lässt `horse1.nif` weg |
| `NIF_DUMP_TEXTURES=<dir>` | Dumpt eingebettete Texturen als PNG |
| `TERRAIN_DUMP=<pfad>` | Schreibt den rohen RGBA-Terrain-Bake |
| `MAP_MANIFEST=<pfad>` | Überschreibt den Manifest-Pfad |
| `NO_VSYNC` | Schaltet VSync für Messungen aus |
| `PERF_LOG` | Bevy-Diagnostics und Frame-Log an |
| `cargo run -p mapreport -- <name>` | Prüft eine Karte und ihre Assets |
| `nifdump --sweep <client>` | Body-Sweep über den ganzen Client |
| `NIF_ANIM_DETAIL=1` mit `nifdump --parse` | Key-Zeiträume und Translationspannen pro `NiTransformData` |
| `crash.log` | Panic-Hook schreibt Ort, Meldung und Backtrace ins Arbeitsverzeichnis |
