# Inventar-Helfer

Eine Mod für Cinnabar: Inventar und Kisten sortieren, eigene Layouts als Presets, Mausrad und
Ziehen wie bei Mouse Tweaks, dazu Zoom, Fullbright und ein Menü für alles.

| Bedienung | Wirkung |
| --- | --- |
| **Sortieren** oder Taste `R` | Sortiert das Hauptinventar. Die Schnellleiste bleibt, wie sie ist. |
| **Kiste sortieren** oder `R` über der Kiste | Sortiert die offene Kiste. |
| **Nach Art / Name / Menge** | Wechselt die Reihenfolge. |
| **Alles rein**, **Passendes rein**, **Alles raus** | Verschiebt zwischen Hauptinventar und Kiste. „Passendes“ ist, was schon in der Kiste liegt. |
| **+ Preset** | Merkt sich, welches Item in welchem Slot liegt, auch in der Schnellleiste. |
| Klick auf ein Preset | Räumt das Inventar nach Typ so ein (siehe unten). Der Rest wird in freie Slots sortiert. |
| **Bearbeiten** | Preset neu speichern, umbenennen oder löschen. |
| Mausrad über einem Slot | Runter schiebt einzelne Items weg, hoch holt sie her. |
| Umschalt halten und ziehen | Verschiebt alle Stapel, über die der Zeiger fährt. |
| `C` halten | Zoom. Das Mausrad ändert die Stärke. |
| `G` | Fullbright an und aus. |
| `M` | Öffnet das Menü; `M` oder `Esc` schließt es. |

Im Menü lässt sich jede Funktion einzeln schalten. Dort stehen auch die Helligkeit von
Fullbright (0 bis 1500 %), die Zoomstärke, die Reihenfolge und das Tempo beim Sortieren (2 bis 39 Klicks je Sekunde
oder so schnell es geht) und die Tasten für
Fullbright, Zoom und Menü. Alles gilt sofort und bleibt nach einem Neustart. Oben im
Menü steht die Version der Mod. Das Tempo gilt für die Knöpfe, nicht für Mausrad und Wischen. Bei
Touch-Steuerung gibt es links die Knöpfe „Menü“ und „Zoom“. Verbietet ein Server Zoom oder
Fullbright, bleibt es dort aus.

Presets gehen nach dem Typ, nicht nach dem genauen Item. Farbe und Holzart sind egal: In den
Slot für Wolle kommt der größte Stapel Wolle. Von Schwertern, Werkzeugen und Rüstung kommt das
beste Material in den Slot. Fehlt ein Baublock, ein Essen oder ein Bogen ganz, springt ein
anderer Baublock, anderes Essen oder die Armbrust ein. Verzauberungen kennt die Mod nicht.

Ein zweiter Klick auf einen Knopf bricht laufendes Sortieren ab. Die Mod braucht eine
Cinnabar-Version mit `inventory.press-slot`, `environment.set-gamma` und eingebetteten
`screens`.

## Bauen

```sh
cargo build -p inventar-helfer-mod --release --target wasm32-unknown-unknown --locked
cargo run -p mod-host --bin mod-host --locked -- pack \
  --package examples/mods/inventar-helfer \
  --grants examples/mods/inventar-helfer/grants.json \
  target/wasm32-unknown-unknown/release/inventar_helfer_mod.wasm Inventar-Helfer.wasm
```

Danach in Cinnabar unter Settings → Mods importieren, die Rechte prüfen und einschalten.

Beim Aktualisieren die alte Datei im Ordner `mods` durch die neue gleichen Namens ersetzen. Die
Presets liegen daneben in `Inventar-Helfer.settings.json`; wer die Mod in Cinnabar entfernt,
löscht sie mit. Danach unter Settings → Mods das neue Recht „Fullbright“ einschalten.
