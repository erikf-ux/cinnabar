# Turbo-Helfer

Eine Mod für Cinnabar, die alles in einem Menü vereint: mehr FPS, Sichtweite, Inventar und Kisten
sortieren, eigene Layouts als Presets, Mausrad und Ziehen wie bei Mouse Tweaks, Zoom und
Fullbright. Sie ersetzt den Inventar-Helfer.

| Bedienung | Wirkung |
| --- | --- |
| `M` | Öffnet das Menü; `M` oder `Esc` schließt es. |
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

## Leistung

Das Menü hat die Seiten Leistung, Grafik, Figuren, Inventar und Ansicht. Auf der ersten wählt man
ein Profil. Wer danach etwas von Hand ändert, arbeitet im Profil „Eigenes“ weiter; es beginnt mit
den Werten, die gerade gelten, und ersetzt die vorherigen eigenen.

| Profil | Was es tut |
| --- | --- |
| **Ausgewogen** | Sieht fast aus wie sonst. Begrenzt Partikel, Gedränge und weit entfernte Kisten und Schilder. |
| **Viel FPS** | Weniger Partikel, höchstens 50 Spieler, 40 Tiere und Monster und 48 Items im Bild, kürzere Reichweiten; ohne Wolken, Kantenglättung, Bewegungsunschärfe, dynamisches Licht, Schatten unter Figuren und Kosmetik anderer; Blätter undurchsichtig. Bei Last sinkt die Auflösung, im Hintergrund laufen 20 FPS. |
| **Maximum** | Noch engere Grenzen, dazu 75 % Auflösung, kein weiches Licht, kein Regen, kaum Partikel. |

Die Sichtweite stellt man selbst ein, kein Profil ändert sie. Sie bringt am meisten.

Die Ideen kommen von bekannten Java-Mods, der Code nicht; Java-Mods laufen in Cinnabar nicht:

| Vorbild | Hier |
| --- | --- |
| Sodium | Auflösung, Glättung, Licht, Blätter und Wolken. Nur sichtbare Chunks zu zeichnen, kann Cinnabar schon selbst. |
| Entity Culling | Verdecktes weglassen (in Cinnabar schon an, hier erzwungen); Reichweite von Figuren, Kisten, Schildern, Köpfen und Namen. |
| Optimierungen für viele Spieler | Nur die nächsten Spieler, Tiere, Monster und Items zeichnen, ohne Kosmetik und Schatten. |
| Particle Core | Menge, Höchstzahl und Reichweite der Partikel. |
| FerriteCore | Übereinanderliegende gleiche Biomdaten teilen sich den Speicher (immer an); weniger Töne im Speicher. |
| ModernFix | Im Hintergrund und minimiert weniger FPS. |
| Lithium | Nichts zum Schalten: Die Spiellogik rechnet der Server. |

Weggelassenes fehlt nur im Bild: Ausgeblendete Spieler lassen sich weiter treffen und können
selbst treffen. Ihr Name bleibt zu sehen, soweit Namensschilder reichen. Die nächsten Spieler
werden immer gezeichnet. Betten, Leuchtfeuer und Portale
bleiben so weit sichtbar wie sonst, und Pfeile und Boote zählen bei den Grenzen nicht mit.

Steht ein Regler auf „Spiel“ oder „alle“ oder ist ein Schalter aus, gilt, was in Cinnabar
eingestellt ist. Auflösung und Reichweite der Figuren senkt die Mod nur, sie erhöht sie nie. Wer
eine Einstellung in Cinnabar selbst ändert, überstimmt die Mod, bis sie dort wieder etwas anderes
verlangt oder das Spiel neu startet. Die Mod speichert nichts in den Einstellungen von Cinnabar;
ist sie aus, gelten wieder die eigenen.

„Ferne Landschaft“ zeigt bekanntes Gelände hinter der Sichtweite und kostet eher FPS. Weiches
Licht und Blätter umzuschalten baut alle Chunks neu auf und ruckelt dabei kurz. Was man im Menü
ändert, gilt nach einer knappen halben Sekunde.

## Glas-Design

Inventar, Kisten und andere Container zeichnen sich als abgerundetes Glas: Die Welt dahinter
scheint unscharf durch, dazu heller Rand, Schatten und runde Slots. Auf der Seite Inventar lassen
sich Deckkraft, Unschärfe und Rundung einstellen, das Glas dunkel machen oder ganz abschalten.
Klicks und Slots bleiben, wo sie sind. Symbole, Pfeile und Bilder, die ein Server eigens in seine
Menüs malt, bleiben unverändert. Die Unschärfe kostet etwas Grafikleistung, aber nur, solange ein
Inventar offen ist.

## Chat

Der geöffnete Chat liegt auf denselben Glasflächen wie das Inventar, immer in Dunkel, weil
Chattexte hell sind. Dazu kommt ein langer Verlauf (100 bis 10.000 Zeilen), der bei Server- und
Dimensionswechsel und bei Verbindungsabbrüchen bleibt; eine Linie mit dem Namen des Servers trennt
die Abschnitte. F3 + D leert ihn, und nach einem Neustart des Spiels ist er leer.

Vor jeder Nachricht steht ihre Uhrzeit. Gleiche Nachrichten werden in einer Zeile gezählt, etwa
`[14:32:05] Willkommen! [x5]` mit der Uhrzeit der letzten. Farben, unsichtbare Zeichen und
Leerzeichen zählen dabei nicht, private Nachrichten bleiben immer einzeln. Alles lässt sich auf der
Seite Chat im Menü einstellen.

## Glas in den Menüs

Startbildschirm, Serverliste, Einstellungen, Pause und die übrigen Menüs des Spiels zeichnen sich
mit denselben Reglern als Glas über dem unscharfen Hintergrund, immer in Dunkel, weil ihre Texte
hell sind. Abschalten lässt sich das mit „Glas in allen Menüs“.

Im Menü stehen auch die Helligkeit von Fullbright (0 bis 1500 %), die Zoomstärke, das Tempo beim
Sortieren (2 bis 39 Klicks je Sekunde oder so schnell es geht) und die Tasten. Das Tempo gilt für
die Knöpfe, nicht für Mausrad und Wischen. Bei Touch-Steuerung gibt es links die Knöpfe „Menü“ und
„Zoom“. Verbietet ein Server Zoom oder Fullbright, bleibt es dort aus.

Presets gehen nach dem Typ, nicht nach dem genauen Item. Farbe und Holzart sind egal: In den
Slot für Wolle kommt der größte Stapel Wolle. Von Schwertern, Werkzeugen und Rüstung kommt das
beste Material in den Slot. Fehlt ein Baublock, ein Essen oder ein Bogen ganz, springt ein
anderer Baublock, anderes Essen oder die Armbrust ein. Verzauberungen kennt die Mod nicht.

Ein zweiter Klick auf einen Knopf bricht laufendes Sortieren ab. Die Mod braucht eine
Cinnabar-Version mit `screen.set-glass`, `screen.set-chat`, `screen.set-menu-glass`, `performance.set-options`,
`inventory.press-slot` und `environment.set-gamma`.

## Umsteigen vom Inventar-Helfer

Den Inventar-Helfer ausschalten oder entfernen, sonst reagieren beide auf dieselben Tasten. Wer
seine Presets behalten will, kopiert im Ordner `mods` zuerst `Inventar-Helfer.settings.json` als
`Turbo-Helfer.settings.json` neben `Turbo-Helfer.wasm`; beim Entfernen löscht Cinnabar die alte.

## Bauen

```sh
cargo build -p turbo-helfer-mod --release --target wasm32-unknown-unknown --locked
cargo run -p mod-host --bin mod-host --locked -- pack \
  --package examples/mods/turbo-helfer \
  --grants examples/mods/turbo-helfer/grants.json \
  target/wasm32-unknown-unknown/release/turbo_helfer_mod.wasm Turbo-Helfer.wasm
```

Danach in Cinnabar unter Settings → Mods importieren, die Rechte prüfen und einschalten.
