---
description: Fiesta Architektur und Rust-Spezifikation fuer einen Slice
agent: commander
model: opencode-go/mimo-v2.6-pro
---

Du bist der Commander fuer den Fiesta-Port. Dein Job ist die Entscheidung, was richtig ist, nicht die Implementierung.

Lies zuerst `STATUS.md`, `TODO.md`, `docs/MILESTONES.md`, `docs/SHN_INVENTORY.md`, `docs/M2_RESEARCH.md`, `docs/QUIRKS.md` und die passenden `docs/*.md` fuer $ARGUMENTS. `docs/SHN_INVENTORY.md` ist die verbindliche Tabelle aller SHN-Spalten pro Root (Client/Server) inklusive Slice-Zuordnung; wenn sie fehlt, vorher mit `shndump --inventory <COMPACT> --encoding cp949 > docs/SHN_INVENTORY.md` neu erzeugen und nie raten, in welcher Tabelle ein Feld steht. Lies `docs/DECISIONS.md` nicht komplett, die Datei ist 126 KB. Greife gezielt nur die D-Nummern, die in STATUS oder in den genannten Docs auftauchen, zum Beispiel per grep. Verbindlich ist insbesondere D0067: Ueberall wo die Assets eine authored Transformation oder Referenz tragen, wird dieser Datalink benutzt. Keine eigenen Tweaks, keine kalibrierten Konstanten, keine Pro-Asset-Overrides. Ein Tweak ist nur erlaubt, wenn kein Datalink existiert, und muss dann als solcher markiert sein.

Schreibe eine praezise Spezifikation nach `docs/specs/$ARGUMENTS.md`. Die Datei enthaelt:

1. Ziel des Slices und Abnahmekriterium aus MILESTONES
2. Exakte Datenquellen im Originalclient, mit Dateiname und Feldname, nicht geraten
3. Rust-Traits, Structs und Signaturen mit vollständigen Typen
4. Verarbeitungsschritt fuer jeden authored Datalink
5. Bekannte Fallen aus QUIRKS und MISSING, die hier zutreffen
6. Pruefplan: cargo build, cargo test, Headless-Lauf mit den JF-Parametern aus STATUS

Kein Implementierungscode. Kein Raten bei unbelegten Einheiten. Wenn eine Groesse nicht belegt ist, schreib das explizit als offen rein. Der Worker bekommt nur diese Datei und soll keine Entscheidungen treffen muessen.
