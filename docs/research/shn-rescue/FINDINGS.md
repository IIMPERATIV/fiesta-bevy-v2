# SHN-Rescue: die vier Ausreißer

Stand: 2026-11-29. Alle Angaben gegen `$FIESTA_CLIENT`
gemessen, nicht geraten.

## Ergebnis kurz

Vier Rejections, aber nur zwei echte Fälle:

1. `AuctionCost.shn`: Decryption und Header sind korrekt. Die Zeilen sind
   3 Bytes statt der deklarierten 11. Grund ist Typ 29, den die Referenz
   (`SHNFile.cs::ReadRows`) nicht liest und beim Speichern nicht schreibt.
2. `QuestData.shn` (3 Kopien): Gar nicht im SHN-Container und nicht mit der
   Rolling-XOR-Verschlüsselung. Der Inhalt liegt im Klartext vor. Es sind
   keine eingebetteten SHN-Untertabellen, sondern ein eigener Container mit
   variablen Datensätzen, die Quest-Skripte als NUL-terminierte Strings tragen.

Die deklarierte Länge `7.274.762` bzw. `0` ist bei QuestData bedeutungslos,
weil das SHN-Layout dort gar nicht gilt. Sie ist kein Hinweis auf Kürzung.

## AuctionCost.shn

Datei 278 Bytes, Crypt-Header intakt, `declared = 278`, Payload 242 Bytes.
Nach `fiesta_shn::crypt`:

```
header  0x74C33ED4
count   38
reclen  11
cols    2
  ActionCostGrade  type 29 (U64), declared_len 8
  AuctionValue     type  1 (U8),  declared_len 1
```

`2 + 8 + 1 = 11` stimmt mit `reclen` überein. Die erste Zeile trägt aber den
Marker `3`, nicht `11`. 38 Zeilen à 3 Bytes ergeben exakt die 114 Bytes, die
nach den Spalten übrig sind. 38 Zeilen à 11 Bytes bräuchten 418 Bytes.

Ursache im C#-Referenzcode: der `switch` in `ReadRows` hat keinen Fall `0x1D`.
Typ-29-Spalten werden übersprungen, also 0 Bytes pro Zeile. Dasselbe gilt für
`WriteRows`. Die Datei wurde mit einem Editor gespeichert, der die Spalte
beibehalten, aber ihre Daten nicht geschrieben hat. Der Rust-Reader liest Typ
29 dagegen als `u64` mit 8 Bytes. Deshalb läuft er in `Eof`.

Korrektur: Zeilenbreite aus dem `u16`-Marker nehmen, nicht aus `reclen`.
Für Typ-29-Spalten ohne gespeicherte Bytes bleibt der Wert nicht vorhanden.
Die 38 `AuctionValue`-Werte:

```
0, 0, 0, 11, 0, 1, 0, 0, 0, 0, 10, 0, 0, 0, 11, 0, 5, 0, 0, 0,
0, 20, 1, 0, 0, 11, 0, 1, 0, 0, 0, 0, 4, 2, 0, 0, 11, 0
```

Vollständige Tabelle: `out/AuctionCost.txt`.

Wichtig: `ItemActionCondition.shn` und `ItemActionEffect.shn` haben ebenfalls
Typ-29-Spalten, dort sind aber echte 8 Bytes pro Spalte vorhanden. Die
Korrektur darf also nicht global „Typ 29 = 0 Bytes" heißen, sondern muss
satzweise aus dem Marker entschieden werden.

## QuestData.shn

Keine Verschlüsselung. Die Skripttexte stehen ab Offset `0x2AC` (Client) bzw.
`0x254` (Shader) im Klartext, mit CRLF-Zeilenumbrüchen. CP949-Kommentare
kommen vor.

Layout:

```
u32                globaler Präfix
dann n Datensätze:
  u32 size         Länge dieses Datensatzes, aber ohne die 4 Bytes Präfix
  index, id1, id2, flags, extra
  Binärblock       Zeiger/ID-Felder variabler Länge
  Skriptstrings    NUL-terminiert: SAY / IF / GOTO / END / ACCEPT / DONE /
                   LINK / CREATE_ITEM / DELETE_ITEM / SET_ / GET_ / ; / :MARK...
```

Der Walker über `size` endet in allen drei Dateien exakt auf der Dateigröße,
kein Rest, keine Überlappung. Das ist der Beleg, dass die Struktur stimmt.

Zwei Header-Varianten:

| Kopie | Größe | Datensätze | Headerfelder |
|---|---:|---:|---|
| Client/ressystem | 2.140.480 | 2.304 | `u32` |
| Server/9Data/Shine | 2.140.480 | 2.304 | `u32`, byte-identisch zu Client |
| Client/shader/ressystem | 839.178 | 970 | `u16` |

Client und Server haben SHA-256 `8c4ba172…cc8b8`. Der Shader ist eine
kürzere, andere Fassung mit `u16`-ID-Feldern.

Inhalt der Client-Fassung: 2.304 Quest-Datensätze, 524.542 Zeichen
Skripttext, 458 Datensätze mit koreanischen Kommentaren. Häufigste
Kommandos: `SAY` 19.743, `END` 9.376, `GOTO` 3.005, `IF` 3.001,
`ACCEPT` 2.375, `DELETE_ITEM` 1.474, `LINK` 351, `CREATE_ITEM` 204.

Die vollständigen Extrakte liegen in `out/QuestData-client.txt`,
`out/QuestData-server.txt` und `out/QuestData-shader.txt`.

## Reproduzieren

```
python docs/research/shn-rescue/decode.py auction <AuctionCost.shn>
python docs/research/shn-rescue/decode.py quest   <QuestData.shn> <out.txt>
python docs/research/shn-rescue/decode.py both    <COMPACT-root> docs/research/shn-rescue/out
```

Der Code übernimmt `crypt()` eins zu eins aus `crates/fiesta-shn`, damit die
Ergebnisse mit dem Rust-Reader vergleichbar bleiben.

## Offen

Das Rescue-Tool schreibt nur Texte, es ändert `fiesta-shn`, `shndump` und den
Verify-Gate nicht. Die Coverage meldet die vier Dateien weiterhin als
`SHN_ALTERNATE_CONTAINER` / `SHN_ROW_DATA_SHORT`. Für echte Integration in
den Reader wären nötig: markerbasierte Zeilenbreite, ein Quest-Container-Typ
im Crate, ein `shndump`-Modus und ein regenerierter Coverage-Report.
