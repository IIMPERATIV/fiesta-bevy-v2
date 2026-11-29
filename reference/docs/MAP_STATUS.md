# Kartenstatus

Stand: 2026-11-25

Aktualisierungshinweis 2026-11-26: die Root-Pfade zeigen jetzt auf `COMPACT/Client`
(`D0054`), und D0042 hat die Partikel-Blocker `MaraFire.nif` / `WoodHeap1.nif`
behoben und damit 33 Karten freigegeben. Die Tabellen unten sind der Stand vom
25.11. und listen diese beiden NIFs noch als offen.

Scan ueber drei Client-Roots: canonical 2016, NA2016 und TW2008. 149 unique SHMDs. Die fruehere Zaehlung 148 kam aus canonical plus NA2016; `kdminidragon` liegt nur im TW2008-Client.

Debugging-Regeln: `docs/QUIRKS.md`. M3-Umfang: `docs/MILESTONES.md`.

Legende:

- **fertig**: gerendert, Report clean, Kamera, Boden/Texturen und vorhandene Animationen geprueft. Partikel und Shader-Map-Komposition sind separat vertagt.
- **angefangen**: rendert, aber ein bekannter visueller Punkt ist offen.
- **offen**: noch nicht portiert.
- **T**: Terrain aus INI und HTD. **Props**: Platzierungen, nicht Instanzen.
- **NIFs**: unique referenzierte Dateien. **Assets**: NIF-Body broken oder Referenz fehlt.
- **Features**: N = `NiTransformController`, U = `NiTextureTransformController`, M = Morph, S = Shader-Maps, P = Partikel (erfasst, rendern noch nicht).

## Uebersicht

| Status | Karten |
|---|---:|
| fertig | 2 |
| angefangen | 2 |
| offen | 145 |
| Karten mit kaputten NIFs (gesamt) | 48 |
| Karten mit fehlenden Referenzen (gesamt) | 3 |
| Terrain / Objekt-basiert | 55 / 94 |

## Fertig

| Karte | Client | Beleg | Notiz |
|---|---|---|---|
| `Eld` | NA2016 | `screenshots/m3/Eld.png`, `screenshots/m3/Eld_close.png` | Winter-Variante als `eld_winter` im Manifest, noch kein eigener Screenshot. |
| `Rou` | NA2016, TW2008, canonical | `screenshots/m3/Rou_normal.png`, `screenshots/m3/Rou_tw2008.png`, `screenshots/m3/Rou_winter.png` | `sea.nif` sichtbar, Bake quadratisch und 180 Grad gedreht. |

## Angefangen

| Karte | Client | Beleg | Offen |
|---|---|---|---|
| `Adl` | NA2016, canonical | `screenshots/m3/Adl.png`, `screenshots/m3/Adl_close.png` | Terrain, Boden, Props und Texturen laufen. Sky geparkt, Town/Field-Layer-Split offen. `WoodHeap1.nif` broken. |
| `Urg` | NA2016 | `screenshots/m3/Urg.png`, `screenshots/m3/Urg_lit.png`, `screenshots/m3/Urg_town.png` | 257x257 HTD, 9 Layer, 2.243 Platzierungen, 51 NIFs, 280.608 unique / 1.247.810 instanced Tris. Sky stationaer hinter der Map per zweiter Kamera (`sky_scale=1.5`), Pre-Sky sichtbar; offene Kante der `sky`-Mesh in manchen Blickwinkeln. Wasser, UV- und Node-Animationen laufen. Offen: HTD/Ground-NIF-Overlap (gruene Streifen an Klippen/Treppen, wie Rou), `MaraFire.nif` und `WoodHeap1.nif` broken, grau/blaue Fluss-Terrasse pruefen. |

## Offen

### resmap/field (101)

| Karte | T | Props | NIFs | Assets | Features |
|---|---|---:|---:|---|---|
| `(direkt)/Urg_Alruin` | - | 84 | 86 | ok | NUMP |
| `adlthorn01/AdlThorn01` | - | 24 | 28 | ok | NUSP |
| `adlval01/AdlVal01` | x | 142 | 144 | 1 broken | NUSP |
| `aldn01/AlDn01` | - | 20 | 24 | ok | NMP |
| `aldn02/AlDn02` | - | 20 | 24 | ok | NMP |
| `arkdn01/ArkDn01` | - | 38 | 43 | ok | NUSP |
| `b_albi/B_Albi` | - | 7 | 10 | ok | NUSP |
| `b_cracker/B_Cracker` | - | 6 | 8 | ok | NUP |
| `bera/bera` | x | 90 | 96 | ok | NUMSP |
| `berfrz01/BerFrz01` | x | 67 | 85 | 1 broken | NUSP |
| `berkal01/BerKal01` | x | 42 | 44 | ok | NUMP |
| `bervale01/BerVale01` | x | 128 | 133 | 2 broken | NUMSP |
| `bfgate01/BFGate01` | - | 1 | 12 | ok | NS |
| `bh_albi/BH_Albi` | - | 7 | 10 | ok | NUSP |
| `bh_cracker/BH_Cracker` | - | 7 | 9 | 1 broken | NUP |
| `bh_helga/BH_Helga` | - | 1 | 6 | ok | P |
| `cemdn01/CemDn01` | - | 6 | 10 | ok | NUP |
| `cemdn02/CemDn02` | - | 6 | 10 | ok | NUP |
| `croad01/Croad01` | x | 30 | 32 | ok | NUP |
| `croad01d/Croad01D` | - | 6 | 7 | ok | N |
| `darkcave/DarkCave` | - | 0 | 2 | ok | NUP |
| `darktown/DarkTown` | x | 32 | 36 | 1 broken | NUMP |
| `e_hwin/E_Hwin` | - | 2 | 4 | ok | NP |
| `e_olympic/E_Olympic` | x | 62 | 75 | 1 broken | NUSP |
| `echocave/EchoCave` | - | 3 | 5 | ok | S |
| `eldcem01/EldCem01` | x | 51 | 53 | 4 broken | NUSP |
| `eldcem02/EldCem02` | x | 65 | 66 | 4 broken | NUSP |
| `eldfor01/EldFor01` | x | 55 | 57 | 1 broken | NUSP |
| `eldgbl01/EldGbl01` | x | 77 | 76 | 1 broken | NP |
| `eldgbl01d/EldGbl01D` | - | 19 | 20 | ok | NP |
| `eldgbl02/EldGbl02` | x | 65 | 67 | 1 broken | NP |
| `eldpri/EldPri` | - | 0 | 2 | ok | S |
| `eldpri01/EldPri01` | x | 89 | 92 | ok | NUP |
| `eldpri02/EldPri02` | x | 56 | 59 | ok | NUP |
| `eldpri02d/EldPri02D` | - | 18 | 19 | ok | N |
| `eldpridn01/EldPriDn01` | - | 5 | 12 | 1 broken | NSP |
| `eldpridn02/EldPriDn02` | - | 4 | 12 | 1 broken | NP |
| `eldpridn02/Job2_Dn02` | - | 76 | 78 | 1 broken | NUSP |
| `eldsleep01/EldSleep01` | x | 89 | 92 | ok | NUSP |
| `elfdn01/ElfDn01` | - | 14 | 15 | ok | NUP |
| `elfdn02/ElfDn02` | - | 14 | 15 | ok | NUP |
| `eventf/EventF` | x | 59 | 63 | 1 broken | NUSP |
| `eventf01/EventF01` | x | 60 | 61 | 2 broken | NP |
| `fbattle01/Fbattle01` | - | 1 | 3 | ok | NP |
| `fbattle02/Fbattle02` | x | 16 | 17 | 1 broken | N |
| `fbattle03/Fbattle03` | - | 0 | 1 | ok | N |
| `fbattle04/Fbattle04` | - | 3 | 7 | ok | NUS |
| `firedn01/FireDn01` | - | 14 | 16 | ok | NP |
| `firedn02/FireDn02` | - | 14 | 15 | ok | NP |
| `fordn01/ForDn01` | - | 12 | 15 | ok | NUP |
| `fordn02/ForDn02` | - | 12 | 15 | ok | NUP |
| `gbhouse/GBHouse` | - | 0 | 6 | ok | NUP |
| `gbhouse/GBHouse2` | - | 0 | 6 | 1 missing | NUP |
| `gbldn01/GblDn01` | - | 8 | 10 | 1 broken | NP |
| `gbldn02/GblDn02` | - | 8 | 10 | 1 broken | NP |
| `goldcave/GoldCave` | - | 1 | 3 | ok | S |
| `guildt01/GuildT01` | - | 1 | 3 | ok | NP |
| `guildt02/GuildT02` | x | 16 | 17 | 1 broken | N |
| `guildt03/GuildT03` | - | 0 | 1 | ok | N |
| `guildt04/GuildT04` | x | 64 | 66 | 2 broken | NP |
| `job1_dn01/Job1_Dn01` | - | 0 | 3 | ok | NUP |
| `job2_dn01/Job2_Dn01` | x | 1 | 3 | ok | NU |
| `job2_dn02/Job2_Dn02` | x | 55 | 56 | 2 broken | NP |
| `job2_timeg/Job2_TimeG` | - | 0 | 2 | ok | U |
| `lfield02d/LField02D` | - | 2 | 4 | ok | NP |
| `linkfield01/linkfield01` | x | 15 | 17 | ok | NUP |
| `linkfield02/linkfield02` | x | 16 | 18 | ok | NUP |
| `m_plays01/M_plays01` | - | 1 | 5 | ok | NUP |
| `ox_field/OX_field` | - | 1 | 4 | ok | NUP |
| `pridn01/PriDn01` | - | 10 | 12 | ok | NUP |
| `pridn02/PriDn02` | - | 10 | 12 | ok | NUP |
| `psyin/PsyIn` | - | 22 | 46 | ok | NUSP |
| `psyindn02/PsyInDn02` | - | 22 | 46 | ok | NUSP |
| `psyout/PsyOut` | - | 58 | 62 | ok | NUP |
| `qfield01/QField01` | - | 0 | 1 | ok | - |
| `qfield02/QField02` | - | 0 | 1 | ok | - |
| `qfield03/QField03` | - | 3 | 4 | ok | NUP |
| `qfield04/QField04` | - | 9 | 10 | ok | NUP |
| `r_helga01/R_Helga01` | - | 9 | 14 | ok | NUP |
| `roucos01/RouCos01` | x | 74 | 70 | 1 broken | NUP |
| `roucos02/RouCos02` | x | 77 | 76 | 1 broken | NUP |
| `roucos03/RouCos03` | x | 86 | 77 | 1 broken | NUP |
| `roun/RouN` | x | 54 | 65 | 1 broken | NUMP |
| `routemdn01/RouTemDn01` | - | 1 | 3 | 1 broken | NP |
| `routemdn02/RouTemDn02` | - | 12 | 13 | ok | NUMP |
| `rouval01/RouVal01` | x | 57 | 61 | 1 broken | NUSP |
| `rouval02/RouVal02` | x | 53 | 45 | 2 broken | NP |
| `swadn01/SwaDn01` | - | 22 | 26 | 3 broken | NUMSP |
| `swadn02/SwaDn02` | - | 23 | 27 | 3 broken | NUMSP |
| `urg_alruin/Urg_Alruin` | x | 84 | 77 | ok | NUMP |
| `urgd/UrgD` | - | 12 | 14 | ok | N |
| `urgdark01/UrgDark01` | x | 52 | 53 | 1 broken | NUP |
| `urgfire01/UrgFire01` | x | 45 | 51 | 1 broken | NUP |
| `urgfiredn01/UrgFireDn01` | - | 8 | 9 | ok | UP |
| `urgswa01/UrgSwa01` | x | 47 | 54 | 1 broken | NP |
| `urgswadn01/UrgSwaDn01` | - | 2 | 4 | ok | NP |
| `valdn01/ValDn01` | - | 1 | 2 | ok | P |
| `valdn02/ValDn02` | - | 1 | 2 | ok | P |
| `wedding/wedding` | - | 7 | 14 | ok | NUMP |
| `windycave/windycave` | - | 4 | 7 | ok | NSP |

### resmap/idfield (17)

| Karte | T | Props | NIFs | Assets | Features |
|---|---|---:|---:|---|---|
| `idfield/adlf/AdlF` | x | 137 | 150 | 2 broken | NUMSP |
| `idfield/adlfh/AdlFH` | x | 143 | 154 | 2 broken | NUSP |
| `idfield/beramoebius/BeraMoebius` | x | 12 | 13 | ok | NMP |
| `idfield/idgate01/IDGate01` | - | 5 | 6 | ok | P |
| `idfield/leviathan/Leviathan` | - | 15 | 23 | ok | NUP |
| `idfield/rout/RouT` | x | 54 | 68 | 1 broken | NUMP |
| `idfield/sd_vale01/SD_Vale01` | x | 23 | 26 | ok | NUP |
| `idfield/siren/Siren` | - | 8 | 17 | ok | NUSP |
| `idfield/swar/SWar` | - | 18 | 40 | ok | NUSP |
| `idfield/tower01/Tower01` | - | 17 | 22 | ok | NU |
| `idfield/tower02/Tower02` | - | 0 | 4 | ok | NU |
| `idfield/tower03/Tower03` | - | 0 | 3 | ok | NUM |
| `idfield/urgdragon/UrgDragon` | - | 13 | 14 | ok | NP |
| `idfield/warbl/WarBL` | - | 37 | 38 | ok | N |
| `idfield/warh/WarH` | - | 13 | 19 | ok | NUSP |
| `idfield/warl/WarL` | - | 2 | 6 | ok | NUS |
| `idfield/warn/WarN` | - | 7 | 11 | ok | NUP |

### resmap/kdfield (25)

| Karte | T | Props | NIFs | Assets | Features |
|---|---|---:|---:|---|---|
| `kdfield/kdantihenis/KDAntiHenis` | x | 57 | 58 | 2 broken | NP |
| `kdfield/kdarena/KDArena` | - | 3 | 6 | ok | NUS |
| `kdfield/kdcake/KDCake` | x | 0 | 3 | ok | NP |
| `kdfield/kdeddyhill/KDEddyHill` | x | 60 | 61 | 2 broken | NP |
| `kdfield/kdegg/KDEgg` | - | 61 | 72 | ok | NUMSP |
| `kdfield/kdenmaze/KDEnMaze` | - | 0 | 1 | ok | P |
| `kdfield/kdfargels/KDFargels` | x | 64 | 73 | ok | NUP |
| `kdfield/kdgoldhill/KDGoldHill` | x | 43 | 44 | 2 broken | NP |
| `kdfield/kdgreenhill/KDGreenHill` | x | 22 | 24 | ok | NSP |
| `kdfield/kdhbat1/KDHBat1` | - | 1 | 2 | ok | P |
| `kdfield/kdhenis/KDHenis` | - | 57 | 56 | 2 broken, 2 missing | NP |
| `kdfield/kdhero/KDHero` | - | 0 | 2 | ok | NUP |
| `kdfield/kdhoneying/KDHoneying` | x | 60 | 61 | 2 broken | NP |
| `kdfield/kdkingkong/KDKingkong` | x | 28 | 29 | ok | NUMP |
| `kdfield/kdmdragon/KDMDragon` | x | 45 | 46 | 2 broken | NP |
| `kdfield/kdmine/KDMine` | - | 8 | 10 | 1 broken | NSP |
| `kdfield/kdminidragon/KDMiniDragon` | - | 49 | 50 | ok | NP |
| `kdfield/kdprtship/KDPrtShip` | x | 39 | 40 | 3 broken | NUMP |
| `kdfield/kdsoccer/KDSoccer` | - | 1 | 4 | ok | NUP |
| `kdfield/kdsoccer_w/KDSoccer_W` | - | 0 | 3 | ok | NU |
| `kdfield/kdspider/KDSpider` | - | 0 | 2 | ok | NUP |
| `kdfield/kdspring/KDSpring` | - | 23 | 26 | ok | NMSP |
| `kdfield/kdunhall/KDUnHall` | - | 0 | 2 | ok | NUP |
| `kdfield/kdvictor/KDVictor` | - | 20 | 22 | ok | NP |
| `kdfield/kdwater/KDWater` | x | 98 | 102 | ok | NUMP |

### resmap/mhfield (2)

| Karte | T | Props | NIFs | Assets | Features |
|---|---|---:|---:|---|---|
| `mhfield/MHBasic` | - | 17 | 21 | ok | NU |
| `mhfield/mhbasic/MHBasic` | x | 17 | 21 | ok | NU |

### reschar (1)

| Karte | T | Props | NIFs | Assets | Features |
|---|---|---:|---:|---|---|
| `reschar/kq_gate5/KDGoldHill` | - | 44 | 44 | 2 broken, 1 missing | NP |

## Blocker

### Fehlende Referenzen

| Karte | Fehlt |
|---|---|
| `gbhouse/GBHouse2` | `resmap/field/gbhouse/gamble_slotgame.nif` |
| `reschar/kq_gate5/KDGoldHill` | `resmap/nifs/kdnif/kq_gate5.nif` |
| `kdfield/kdhenis/KDHenis` | `resmap/kdfield/kdhenis/kdantihenis_gate.nif`, `resmap/kdfield/kdhenis/kdantihenis_wall.nif` |

### Kaputte NIFs

| Karte | Dateien |
|---|---|
| `reschar/kq_gate5/KDGoldHill` | `MaraFire.nif`, `WoodHeap1.nif` |
| `adl/Adl` | `WoodHeap1.nif` |
| `adlval01/AdlVal01` | `WoodHeap1.nif` |
| `berfrz01/BerFrz01` | `WoodHeap1.nif` |
| `bervale01/BerVale01` | `MaraFire.nif`, `WoodHeap1.nif` |
| `bh_cracker/BH_Cracker` | `WoodHeap1.nif` |
| `darktown/DarkTown` | `MaraFire.nif` |
| `e_olympic/E_Olympic` | `WoodHeap1.nif` |
| `eldcem01/EldCem01` | `MaraFire.nif`, `TreeThin2.nif`, `skeleton_monolith_blood.nif`, `treeThin.nif` |
| `eldcem02/EldCem02` | `TreeThin2.nif`, `WoodHeap1.nif`, `skeleton_monolith_blood.nif`, `treeThin.nif` |
| `eldfor01/EldFor01` | `DarkVally_Frog.nif` |
| `eldgbl01/EldGbl01` | `WoodHeap1.nif` |
| `eldgbl02/EldGbl02` | `WoodHeap1.nif` |
| `eldpridn01/EldPriDn01` | `light_effect.nif` |
| `eldpridn02/EldPriDn02` | `light_effect.nif` |
| `eldpridn02/Job2_Dn02` | `WoodHeap1.nif` |
| `eventf/EventF` | `WoodHeap1.nif` |
| `eventf01/EventF01` | `MaraFire.nif`, `WoodHeap1.nif` |
| `fbattle02/Fbattle02` | `TreeThin2.nif` |
| `gbldn01/GblDn01` | `MaraFire.nif` |
| `gbldn02/GblDn02` | `MaraFire.nif` |
| `guildt02/GuildT02` | `TreeThin2.nif` |
| `guildt04/GuildT04` | `MaraFire.nif`, `WoodHeap1.nif` |
| `job2_dn02/Job2_Dn02` | `DarkVally_Frog.nif`, `WoodHeap1.nif` |
| `roucos01/RouCos01` | `MaraFire.nif` |
| `roucos02/RouCos02` | `MaraFire.nif` |
| `roucos03/RouCos03` | `MaraFire.nif` |
| `roun/RouN` | `MaraFire.nif` |
| `routemdn01/RouTemDn01` | `dn01_FIRE.nif` |
| `rouval01/RouVal01` | `WoodHeap1.nif` |
| `rouval02/RouVal02` | `MaraFire.nif`, `WoodHeap1.nif` |
| `swadn01/SwaDn01` | `MaraFire.nif`, `WoodHeap1.nif`, `airbubble.nif` |
| `swadn02/SwaDn02` | `MaraFire.nif`, `WoodHeap1.nif`, `airbubble.nif` |
| `urg/Urg` | `MaraFire.nif`, `WoodHeap1.nif` |
| `urgdark01/UrgDark01` | `MaraFire.nif` |
| `urgfire01/UrgFire01` | `MaraFire.nif` |
| `urgswa01/UrgSwa01` | `WoodHeap1.nif` |
| `idfield/adlf/AdlF` | `MaraFire.nif`, `WoodHeap1.nif` |
| `idfield/adlfh/AdlFH` | `MaraFire.nif`, `WoodHeap1.nif` |
| `idfield/rout/RouT` | `MaraFire.nif` |
| `kdfield/kdantihenis/KDAntiHenis` | `MaraFire.nif`, `WoodHeap1.nif` |
| `kdfield/kdeddyhill/KDEddyHill` | `MaraFire.nif`, `WoodHeap1.nif` |
| `kdfield/kdgoldhill/KDGoldHill` | `MaraFire.nif`, `WoodHeap1.nif` |
| `kdfield/kdhenis/KDHenis` | `MaraFire.nif`, `WoodHeap1.nif` |
| `kdfield/kdhoneying/KDHoneying` | `MaraFire.nif`, `WoodHeap1.nif` |
| `kdfield/kdmdragon/KDMDragon` | `MaraFire.nif`, `WoodHeap1.nif` |
| `kdfield/kdmine/KDMine` | `MaraFire.nif` |
| `kdfield/kdprtship/KDPrtShip` | `MaraFire.nif`, `WoodHeap1.nif`, `airbubble.nif` |

### Haeufigste kaputte NIFs

Stand nach den Partikel-Fixes (`DECISIONS.md` 0042): `WoodHeap1.nif`,
`MaraFire.nif`, `airbubble.nif`, `skeleton_monolith_blood.nif`,
`light_effect.nif`, `dn01_FIRE.nif` und `DarkVally_Frog.nif` parsen wieder.
Die verbliebenen Karten-Blocker sind die 10.1-Reste.

| Datei | Karten |
|---|---:|
| `TreeThin2.nif` | 4 |
| `treeThin.nif` | 2 |

`MaraFire.nif` und `WoodHeap1.nif` sind behoben und blockieren keine Karte
mehr. Die 10.1-Reste (`TreeThin2.nif`, `treeThin.nif`, `MapLinkGate.nif`,
`EnvSet.nif`, `RouTempDn01_ground.nif`) bleiben bis zum 10.1-Pass offen.

## Naechste Kandidaten

Saubere Karten ohne broken Assets, sortiert nach Aufwand:

| Karte | T | Props | NIFs | Features | Warum |
|---|---|---:|---:|---|---|
| `bera/bera` | x | 90 | 96 | NUMSP | Terrain-Stadt, Manifest-Eintrag liegt schon, 0 broken |
| `urg_alruin/Urg_Alruin` | x | 84 | 77 | NUMP | grosse Aussenkarte, 0 broken |
| `berkal01/BerKal01` | x | 42 | 44 | NUMP | Terrain-Variante, 0 broken |
| `eldsleep01/EldSleep01` | x | 89 | 92 | NUSP | Terrain, 0 broken, shader maps |
| `elfdn01/ElfDn01` | - | 14 | 15 | NUP | kleiner Dungeon, 15 NIFs, 0 broken |
| `firedn01/FireDn01` | - | 14 | 16 | NP | kleiner Dungeon, 16 NIFs, 0 broken |
| `idfield/beramoebius/BeraMoebius` | x | 12 | 13 | NMP | Terrain-Instanz, 13 NIFs, 0 broken |

## Reihenfolge

1. Bera portieren. Terrain-Pfad und Manifest stehen, die Karte ist clean.
2. `MaraFire.nif` und `WoodHeap1.nif` fixen und den Body-Sweep wiederholen. Das raeumt die meisten broken-Maps ab.
3. Einen kleinen Dungeon portieren (ElfDn01/02 oder FireDn01/02) fuer Innenlicht, Portale und Fog.
4. Adl abschliessen: Sky pro Karte oder Depth-Pass, Town/Field-Layer-Split.
5. Danach die Partikel- und Event-Karten (KD*, War*, Siren, SWar), weil sie Partikel und Controller brauchen.

Die Einzelpruefung pro Karte bleibt `cargo run -p mapreport -- <name>` plus ein Screenshot mit `--map <name>`.
