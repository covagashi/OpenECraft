# Berichte, Formulare und die Projektprüfung

Berichte als Fenster, CSV / Excel oder mitlaufende Berichtsseiten, Schriftfelder und Berichtsformulare (auch grafische und eigene gezeichnete Formulare) und die Projektprüfung mit ihrer Meldungsverwaltung.

## Berichte

Inhaltsverzeichnis, Betriebsmittelliste, Stückliste (mit Artikeln und Preisen),
Klemmenplan, Verbindungsliste, SPS-Zuordnungsliste, Potenzialübersicht, Kabelübersicht,
Kabelplan — in einem Fenster,
als CSV-Export oder als mitlaufende Berichtsseiten eingefügt.

Der Filter des Fensters *Berichte* findet einen Bericht über seinen Titel, seinen Namen
oder die Normen, denen er folgt, ohne Rücksicht auf Groß-/Kleinschreibung, Leerzeichen
und Bindestriche: `VDE 0100 600`, `0100-600` oder
`IEC 60364-6` finden die drei Prüfprotokolle, `ISO 13849` die Sicherheitsfunktionen,
`60909` den Kurzschlussbericht (`list_reports` mit `search` auf der
Befehlszeile).

Betriebsmittelliste und Schaltschranklegende zeigen Hersteller, Typnummer und
Bestellnummer der Artikel eines Betriebsmittels (Spalten *Hersteller*, *Typnummer*,
*Bestellnummer*, gezeigt, wenn ein aufgeführter Artikel einen Wert hat). Ein
Betriebsmittel mit mehreren Artikeln hat eine Zeile je Artikel: seine eigenen Werte in
der ersten Zeile, das Betriebsmittelkennzeichen in jeder Zeile, damit Filter und
Sortierung die Artikel bei ihrem Betriebsmittel halten; ein Berichtsformular mit
*Wiederholte Werte der ersten Spalte leer lassen* zeigt das Kennzeichen nur einmal.

**Strukturkennzeichenübersicht, Kabel- und Kanalsummen**: die
*Strukturkennzeichenübersicht* listet jedes Kennzeichen der
Strukturkennzeichenverwaltung und jeden Code der Seitenaspekte (`=POWER`, `+CAB1`,
`&EFS` …) mit seiner Beschreibung und der Zahl der Seiten und Betriebsmittel, die es
tragen, die Ebenen des Seitenbaums zuerst: die Legende vorne in der Dokumentation.
*Kabelsummen je Typ* summiert die Kabellängen je Artikel (Kabel ohne Artikel je Typ,
Adern und Querschnitt) mit einer Summenzeile; Kabel ohne Länge ergänzen `+ ?`.
*Summen Kabelkanäle und Tragschienen (Stangen)* summiert die Zuschnittlängen der
Kabelkanäle und Tragschienen aller Gehäuse je Artikel und nennt die zu bestellenden
Stangen: von der Länge in den Daten des Artikels `Stock length: 2000 mm`, sonst von der
Länge eines Artikels, der stückweise verkauft wird, sonst von der Aufbauregel
*Lagerlänge*; die Stücke werden die längsten zuerst aus den Stangen geschnitten, ein
Stück, das länger als eine Stange ist, nimmt ganze Stangen. Mit der Aufbauregel
*Sammelschienensysteme in den Summen der Kanäle und Schienen*
(`panel_rules --busbars_in_totals true`) stehen auch die Sammelschienensysteme darin. Berichtsformulare filtern
sie nach jeder Spalte, z. B. einem Aspekt (`report --kind structure_overview`,
`cable_totals`, `ducts_rails_totals` auf der Befehlszeile).

**Kupferschienen**: Die Auswertung *Kupferschienen* (`copper_bars`) listet die gebogenen
und gebohrten Kupferschienen des Aufbaus (`add_copper_bar`) mit Profil, Anzahl,
gestreckter Länge, der Zahl der Biegungen, Bohrungen und Langlöcher und ihren Problemen.
Auf einer Auswertungsseite ist sie eine Zeichnung für die Werkstatt, zwei Schienen je
Seite: je Schiene ihre Abwicklung mit dem Umriss, den Biegelinien, den Bohrungen und
Langlöchern mit ihren Größen, bemaßt vom Anfang der Schiene und von ihrer unteren Kante,
die gebogene Form mit der Außenlänge jedes Abschnitts und die Biegungen mit Winkel, Richtung (nach oben oder unten, hochkant
zur oberen oder unteren Kante), Radius und Lage in der Reihenfolge, in der sie gebogen
werden; ein Auswertungsformular ohne *graphic* zeigt stattdessen die Liste. Die Seite
steht wie jede Auswertungsseite im PDF- und DXF-Export.

Kabel, das als Meterware verkauft wird, braucht für seine Materialmenge eine positive
Länge. Eine fehlende
Länge wird als `?` gezeigt; haben andere Kabel dieses Artikels Längen, zeigt die Zeile
die bekannte Menge plus `?`. Auch Preise und die Berichtssumme weisen den
unbekannten Anteil aus. Die Kabelprüfung nennt jedes Meterware-Kabel, das eine Länge
braucht.
Kabel, das stückweise gezählt wird, behält seine Menge von einem Stück, wenn keine Länge
angegeben ist.

Kabelartikel können in ihren technischen Daten `Outer diameter: 6.3 mm` angeben. Das
Auswählen
des Artikels übernimmt dieses Maß für die Verlegung; ein Artikel ohne gültiges Maß
kehrt zur Schätzung aus seinen Adern und dem Querschnitt zurück. `apply_cable_part` stellt
dieselbe Katalogoperation über das gemeinsame Befehlsregister bereit.
Die Kabelauswahl enthält projektlokale Artikel ebenso wie den eingerichteten Katalog;
lokale Metadaten und Klassifikationen haben bei wiederholten Artikelnummern Vorrang.
`list_cable_parts` stellt die Auswahl des Projekts und die mitgelieferte für Plugins und
CLI/MCP bereit.

**Verteilerübersicht** (Bericht *Verteilerübersicht*, `board_overview`): Verteiler für
Verteiler – der Schrank, in dem ein Betriebsmittel sitzt, sonst der Ort seines
Kennzeichens (`+UV1`) – jede Schutzeinrichtung des Netzes, jede
Fehlerstrom-Schutzeinrichtung und jeder Überspannungsschutz, die Haupt- und Schalter
am Netz des Verteilers, als Baum: jedes Betriebsmittel unter dem, von dem es im selben
Verteiler gespeist wird (die Sicherungsautomaten unter ihrem Fehlerstromschutzschalter),
in der Reihenfolge des Schaltplans; so ist zu sehen, was das Abschalten eines
Fehlerstromschutzschalters abschaltet; auf der Seite mit Linien von Zweig zu Zweig
gezeichnet, die BMK direkt hinter den Linien. Ein Betriebsmittel, das in keinem Schrank sitzt, gehört zum Verteiler
der Betriebsmittel mit gleicher Funktion und gleichem Ort, die dort sitzen. Jede Zeile nennt die Art (Sicherungsautomat,
Sicherung, Motorschutzschalter, FI/LS-Schalter für einen Leitungsschutzschalter mit
Fehlerstromfunktion, Brandschutzschalter (AFDD) über die technischen
Daten `Arc fault detection: yes` seines Artikels (z. B. `GEN.AFDD-MCB-1PN-B16`, ein
Leitungsschutzschalter mit Fehlerlichtbogen-Erkennung; `no` geht vor die Beschreibung)
oder bei Artikeln ohne sie `AFDD` / `arc fault` in Beschreibung oder technischen Daten,
Fehlerstromschutzschalter, Überspannungsschutz,
Hauptschalter, Schalter), den Typ (`B 16 A`, `40 A RCD 30 mA`, der
*Überspannungsschutz-Typ*), die Phasen, die vorgeschaltete
Fehlerstrom-Schutzeinrichtung, den Funktionstext (*Reserve*, wenn dahinter nichts
angeschlossen ist; ohne Funktionstext, was es speist: `Steckdose: -XD1 – -XD5`), die
Räume seines Stromkreises, die Kabel, die den Verteiler verlassen, mit ihrem Typ und wo
es gezeichnet ist (ein Klick im Bereich *Berichte* springt dorthin). In den
Eigenschaften des Betriebsmittels (Reiter *Betriebsmittel*) nimmt *Verteilerübersicht*
mit *Anzeigen* jedes andere im Verteiler bediente Betriebsmittel auf (z. B. einen
Treppenlichtautomaten) und lässt mit *Ausblenden* eines weg; bei *Automatisch* entscheidet
der Artikel: seine technischen Daten `Distribution board overview: Show` oder `Hide`,
sonst seine Funktionen (Schutz-, Fehlerstrom- und Überspannungsschutzeinrichtungen,
Schalter an der Einspeisung eines Verteilers).

**Berichtsseiten** (*Seiteneigenschaften* einer Berichtsseite, `set_report_page`): die
angezeigten Gruppen – Verteiler, Leisten, Kabel … der ersten Spalte, einzeln angehakt
oder als Muster (`+UV1`, `-X*`) –, die angezeigten Spalten (ein Haken je Spalte), die
Aspekte der Betriebsmittelkennzeichen (*BMK anzeigen als*: vollständiges BMK, Ort und
Betriebsmittel …), der Baum eines Berichts, der einen hat (*Als Baum*), und die grafische Form oder die Tabelle; diese Einstellungen gehören der Seite, auch auf den
Seiten eines Berichtsblocks. *Form* steht oben: bei der Grafik werden nur die Spalten
angeboten, die sie weglassen kann (im Klemmenplan Potential,
Funktionstext und Ort), und ausgeblendete fehlen dann auch in der Grafik. Texte, die zu lang für ihre Spalte sind, werden umgebrochen
(bis zu drei Zeilen). *Auf Folgeseiten fortsetzen*
(`continue_report_page`) fügt nach der Seite Seiten für die Zeilen an, die nicht
passen, und entfernt sie wieder, wenn es weniger Zeilen werden (die Seite wird ein
Berichtsblock, der dem Projekt folgt); *Jede Gruppe auf eigenen Seiten* gibt jedem
Verteiler oder jeder Leiste eigene Seiten, an- und wieder abzuschalten in den
Seiteneigenschaften jeder seiner Seiten (`set_report_page per_group= follow=`). Ein solcher
Block wird nach jeder Änderung nachgeführt, andere Berichtsblöcke mit *Folgt dem Projekt*
ebenso. Seine Seiten bleiben, wo sie sind, wenn sie verschoben werden (z. B. die Seite
eines Verteilers in den Abschnitt seiner Etage); neue Seiten kommen nach der Seite davor.

**Berichtsblöcke nach Strukturebene**: Funktion (`=`) und Ort (`+`), die ein
Berichtsblock seinen Seiten gibt, stellen ihn in die Struktur. `list_report_tree` listet
die Blöcke als Baum nach diesen Ebenen (zuerst die Funktionsebenen, `=A1` über `=A1.P2`,
dann die Orte, in der Reihenfolge der Strukturverwaltung) mit ihren Seiten; feste Seiten
aus einem anderen Projekt sind als `frozen` markiert, die eines Blocks, den dieses
Projekt nicht hat, stehen auf der Ebene ihrer eigenen Struktur. `update_report_level`
erzeugt die Seiten der Blöcke auf einer Ebene und darunter neu (`--function A1`: `=A1`
und `=A1.P2`, nicht `=A10`; `--location` grenzt sie ein, keins von beiden: das ganze
Projekt); die anderen Blöcke behalten ihre Seiten, und feste Seiten bleiben, wie sie
sind. `delete_report_level` löscht die Blöcke einer Ebene mit den Seiten, die sie erzeugt
haben (`remove_report_block` entfernt einen Block und behält seine Seiten); eine
gesperrte oder geschützte Seite verhindert es. Jeder Befehl ist ein Rückgängig-Schritt.
Der Bereich *Auswertungsblöcke* zeigt denselben Baum, einen Block mit der Zahl seiner
Seiten und seiner eingefrorenen, und jede Ebene hat Schaltflächen, um ihre Blöcke neu zu
erzeugen und um sie zu löschen.

## Formulare

Schriftfelder sind Listen aus Linien, Rechtecken, Texten mit Platzhaltern
(`{project}`, `{page}`, `{sheet}`, `{page.previous}` / `{page.next}`, `{rev.date}`,
Revisionstabellen mit `{rev.1.name}`, `{rev.2.name}` …, Benutzereigenschaften
`{prop:Name}` …)
und Bildern, im Schriftfeldeditor bearbeitet und als Dateien weitergegeben; eines je
Projekt mit einer
Abweichung je Seite (mitgeliefert: Standard, Compact, None). Texte können fett, kursiv und
gedreht sein (z. B. 90° für aufwärts laufende Texte) und einen Breitenfaktor haben (0,8:
die schmale Schrift von CAD-Schriftfeldern); eine größte Breite verkleinert längere Werte,
gemessen mit den Breiten der Buchstaben, wie die PDF- und SVG-Exporte sie zeichnen. Ein
Schriftfeld kann aus einer DXF- oder DWG-Zeichnung gelesen werden
(`title_block_from_dxf` mit dem Inhalt einer DXF-Datei, `title_block_from_file` auf der
Kommandozeile): die Linien (mit ihren Linienstärken), Polylinien und Texte (Ausrichtung,
Höhe, Breitenfaktor) eines Blocks oder der Zeichnung in einem Rechteck, darüber
hinauslaufende Linien an seinen Kanten abgeschnitten, Attribute als die zu ihren Namen
angegebenen Platzhalter (`DRAWINGTITLE1={page.description}`), verschachtelte Blöcke
aufgelöst, nicht geplottete Layer ausgelassen. Ein Rechteck, das niedriger als der
Schriftfeldbereich ist, sitzt unten rechts darin; ein höheres braucht seine Höhe als
*Höhe des Schriftfelds* des Plotrahmens (`set_frame title_height=…`). Ein
Bildelement behält sein eigenes
Bild
(PNG, JPEG, z. B. das Firmenlogo, das mit der Schriftfelddatei mitwandert) oder zeigt das
Projektlogo aus *Projekteigenschaften › Logo* (z. B. das des Kunden, in jedem
Projekt anders), in sein Rechteck eingepasst mit seinem Seitenverhältnis; das Deckblatt
zeigt das
Projektlogo über dem Projektnamen oder an einem eigenen Platz (*Projekteigenschaften ›
Logo auf dem Deckblatt*, `set_cover_logo`). Gezeichnete Berichtsformulare nehmen dieselben
Elemente.
In beiden Editoren zeigt ein ausgewähltes Element Griffe: Rechtecke und Bilder werden an
ihren Ecken und Kantenmitten in der Größe geändert, QR-Codes an ihren Ecken (sie bleiben
quadratisch), Linien an ihren Enden; ein runder Griff dreht Linien und Texte in Schritten
von 15° (1° mit gehaltener Alt-Taste), und die Eigenschaften nehmen Breite und Höhe von
Rechtecken und Bildern und die Länge von Linien.
Jedes Element lässt sich auf Seiten bestimmter Typen beschränken (z. B. ein Feld nur auf
Berichtsseiten) oder auf einen ausgefüllten Platzhalter (z. B. die zweite Zeile einer
Revisionstabelle nur mit
`{rev.2.name}`); Linien, Rechtecke und Texte erhalten ihre eigene Farbe, Linien und
Rechtecke
Strichelung. **QR-Codes** kodieren einen Text mit Platzhaltern (z. B. einen Link zum
Projekt in der
Dokumentenverwaltung mit `{project}` und `{page}`). Das Schriftfeld einer Seite ist ihr
eigenes, sonst das ihres Seitentyps (*Schriftfeld nach Seitentyp*), ihres Plotrahmens
(z. B. ein schmaleres für A4 hoch), die Projektvorgabe. `{rev.status}`,
`{rev.approved_by}` und `{rev.approved_date}` zeigen den Stand des Revisionsablaufs
und wer die letzte Revision genehmigt hat.
**Plotrahmen** legen das Papier, den Abstand des Rahmens vom Papierrand (links und rechts,
bei Bedarf oben und unten eigens), die Spalten und Zeilen der Querverweise und ihre
Leisten fest, auch rechts der Zeichenfläche und darunter wiederholt (*Zeilenbeschriftung
auch rechts*, *Spaltenbeschriftung auch unten*; `set_frame` mit `margin_y`,
`right_strip`, `bottom_strip`). Ein Rahmen aus einer Norm des Projekts (*Normen* unten)
wird mit seiner Norm aufgeführt und kann nicht bearbeitet werden: Kopieren Sie ihn, um ihn
zu ändern.
*Spaltennummerierung* (`set_frame` mit `column_numbering`) beginnt die Spalten auf jeder
Seite neu (*Auf jeder Seite neu beginnen*), zählt sie über die Seiten des Projekts weiter (*Über das Projekt*)
oder über die Seiten derselben Struktur (z. B. *Über die Struktur: Funktion*: Die Seiten von
`=A1` zählen gemeinsam weiter, `=A2` beginnt wieder bei 1). Seiten ohne Leisten wie das
Deckblatt fügen keine Spalten hinzu, und Querverweise nennen die Spalten, die die Leisten
zeigen. Sondertexte des Rahmens: `{frame}`, `{frame.paper}`, `{frame.size}`,
`{frame.columns}`, `{frame.rows}`, `{frame.column.first}` und `{frame.column.last}` in
Schriftfeldern; Texte einer Rahmenzeichnung füllen alle Platzhalter der Schriftfelder und
nehmen außerdem `{frame.column}` und `{frame.row}`, die Spalte und Zeile am Text.
**Stempel**: ein großer Text quer über jede Seite, der dem Revisionsablauf folgt, z. B.
ENTWURF, während eine Revision vorbereitet wird, ZUR FREIGABE in der Prüfung, nichts
(oder WIE GEBAUT) nach der
Freigabe (*Formulare › Schriftfelder › Stempel*, `set_stamp`).
**Firmenbibliothek**: Die eigenen Schriftfelder, Berichtsschemata, Auswertungsdefinitionen und Plotrahmen des
Projekts werden
auf dem Artikelserver veröffentlicht und in andere Projekte geladen (*Schriftfelder ›
Firmenbibliothek*, `parts_company_forms` (`publish`); das Veröffentlichen braucht das
Recht, Kataloge zu bearbeiten); Plotrahmen, die eine Norm des Projekts hat, werden beim
Laden ausgelassen und genannt. Berichtsformulare wählen die Spalten, ihre Reihenfolge
(Befehl `move_report_column` für die mitgelieferten Auswertungen),
die Überschrift und
die Zeilen je Berichtsseite, die Ausrichtung jeder Spalte, Spalten, die in einer
Summenzeile
unter der letzten Zeile summiert werden (mit der Einheit ihrer Werte), und die Schattierung
jeder zweiten Zeile.
**Auswertungsdefinitionen** (Roadmap 3.20, erster Schritt): eine Auswertung aus Formaten – die Objekte einer Art (Seiten, Betriebsmittel, Funktionen, Kabel, Artikel oder die Netze, SPS-Kanäle, Schläuche, Rohrmaterialzeilen, PLT-Stellen, Beschriftungen, Verbindungen, Klemmen, Steckerstifte, Anschlusspunkte oder Kabeladern der Analyse), die ein Filter behält, nach Formaten sortiert, mit einer Spalte je Format; eine als optional markierte Spalte entfällt, wenn sie in jeder Zeile leer ist. Gruppenformate fassen alle Objekte mit denselben Werten in einer Zeile zusammen; eine Spalte zeigt dann den Wert des ersten von ihnen oder eine Zusammenfassung (`count`, `sum`, `min`, `max`, `avg` oder `list` der verschiedenen Werte), und eine Summenzeile kann folgen. Eine Menge jedes Objekts (`each`, etwa `connection_points`, `device_functions` oder `device_parts`, ein Artikel je Artikelreferenz des Betriebsmittels, bei Bedarf mit Filter) ergibt stattdessen eine Zeile je Element (keine für ein Objekt, dessen Menge leer ist); Namen werden zuerst am Element, dann am Objekt gelesen (an einem Artikel ist `quantity` die Menge der Referenz, wie eingegeben: die Stückliste zählt auch die Klemmen einer Leiste und die Bestandteile einer Baugruppe und lässt Artikel aus), der Filter der Definition am Objekt. Eine Zeile führt zu ihrer Seite, Funktion, ihrem Betriebsmittel (seiner Hauptfunktion) oder Kabel (seiner Definitionslinie), die eines Elements zu dessen Funktion; eine mit `tags` markierte Spalte enthält Betriebsmittelkennzeichen, eine mit `device_links` markierte listet Kennzeichen, die auf Auswertungsseiten zu ihren Betriebsmitteln verweisen. `define_report` speichert eine Definition im Projekt (eine gleichen Namens wird ersetzt), `list_report_definitions` listet sie auf und `delete_report` löscht eine, die kein Berichtsblock und keine Seite verwendet; jede gespeicherte Definition ist eine Auswertung ihres Namens im Bereich *Berichte*, in `list_reports`, `report --kind`, auf Berichtsseiten und in Auswertungsblöcken. Eine Definition kann einen Code-Schritt eines Plugins nennen (`code`, aufgelistet von `list_report_steps`), der ihre Tabelle in die angezeigte Tabelle verwandelt, für das, was Formate nicht ausdrücken können; ohne dieses Plugin oder wenn der Schritt fehlschlägt, sagt die Auswertung das, und ihre Auswertungsblöcke behalten ihre Seiten; sie zeigt nie die Tabelle ohne den Schritt. Eine Definition einer neueren Version (eine unbekannte Objektart oder Zusammenfassung) bleibt erhalten, wie sie ist, und sagt das ebenfalls. Der Bereich *Auswertungsdesigner* (*Projektdaten › Berichte*) bearbeitet dieselben Definitionen: Objekte, Filter, Zeilen je Element, Gruppen, Sortierungen, Spalten und Code-Schritt, mit einer Vorschau der ersten 50 Zeilen; *Speichern* legt die Definition wie `define_report` ab, ein Rückgängig-Schritt. Die Vorschau entsteht neben dem Fenster, sobald die Eingabe pausiert, mit dem Code-Schritt. Der Entwurf eines Projektfensters bleibt, bis das Projekt geschlossen wird; eine Änderung der gespeicherten Definition durch Rückgängig oder einen anderen Benutzer wird gezeigt oder, wenn der Entwurf Änderungen hat, gemeldet. Eine Definition, die Auswertungsblöcke oder Seiten verwenden, behält ihren Namen. `run_report_definition` führt eine als JSON gegebene Definition aus, ohne sie zu speichern (und ohne ihren Code-Schritt); das Inhaltsverzeichnis entsteht aus einer Definition mit denselben Zeilen wie die mitgelieferte Auswertung. Ein Netz (`"root": "net"`) hat die Eigenschaften `name`, `named` (ein Potenzialname), `type`, `kind`, `voltage`, `color`, `cross_section` (seines Potenzials; `type` wie angezeigt, `kind` wie gespeichert: `L`, `N`, `Pe`, `DcPlus`, `DcMinus`, `Signal` oder `Other`), `connection_points` und `pages`, daneben die des Projekts (`project.name`), und führt zu seinem Potenzialsymbol; mit dem Filter `named` ergibt es die Zeilen der Potenzialübersicht. Ein SPS-Kanal (`"root": "plc_channel"`, gelesen als `address` oder `plc.address`) hat die Eigenschaften `card`, `address`, `type` (DI, DO, AI, AO oder IO), `function_text`, `connected`, `location`, `symbolic`, `data_type`, `channel`, `terminal`, `station`, `controller`, `rack`, `slot`, `byte` und `bit` (die Station der Karte und die Steuerung, deren Adressraum sie nutzt; `byte` und `bit` sind die Zahlen der Adresse), daneben die des Projekts, und führt zu seinem Symbol; er ergibt die Zeilen der SPS-Zuordnungsliste. Ein Schlauch (`"root": "hose"`) hat die Eigenschaften `number`, `from`, `to`, `medium`, `medium_code`, `size`, `color`, `length` (eine Länge in Metern, die gesetzte oder sonst die des Schaltschrankaufbaus, leer, wenn keine bekannt ist), `page`, `routed` (die Länge ist die des Aufbaus), `cut_length`, `type`, `kind`, `part`, `fitting_from`, `fitting_to`, `pressure`, `bends` und `length_text` (die Länge, wie die Liste sie zeigt: `1.20`, ohne Länge `–`) und führt zum Symbol an seinem ersten Ende; er ergibt die Zeilen der Schlauchliste, deren Summe die `sum` von `length` ist. Eine Zeile der Rohr- / Schlauchmaterialliste (`"root": "tubing"`) hat die Eigenschaften `type`, `kind`, `size`, `medium`, `medium_code`, `part`, `pieces`, `length`, `length_text` (die Länge, wie die Liste sie zeigt: `1.20`, ohne Länge `–`), `bends` und `fittings`. Bei beiden sind `medium_code` (`compressed_air`) und `kind` (`hose`, `tube` oder `pipe`) das Medium und der Typ in jeder Sprache; `if(length, format(value_of(length), "0.00"), "–")` zeigt eine Länge wie die Listen. Eine PLT-Stelle (`"root": "pct_loop"`, gelesen als `name` oder `loop.name`) hat die Eigenschaften `name`, `description`, `functions`, `variable`, `range`, `devices`, `status`, `status_code` (`planned`, `in_engineering` oder `engineered`, in jeder Sprache), `variable_code` (der Funktionsbuchstabe, `T`), `defined` (geplant, nicht nur im R&I-Fließschema gefunden) und `missing` (ihre Betriebsmittel, die noch nicht im Schaltplan sind) und führt zu ihrem ersten Instrument; `functions`, `devices` und `missing` sind Listen (`"-K1" in devices`); sie ergibt die Zeilen der PLT-Stellenliste. Eine Beschriftung (`"root": "marker"`, gelesen als `text` oder `marker.text`) hat die Eigenschaften `material`, `category`, `category_code` (`device`, `terminal`, `wire` oder `cable`, in jeder Sprache), `text`, `count` (eine Zahl) und `enclosure` sowie `group`, wozu sie gehört; sie ergibt die Zeilen der Beschriftungsauswertung, und die `sum` von `count`, gruppiert nach `material`, ergibt die Stückzahlen des Beschriftungsmaterials. Eine Verbindung (`"root": "connection"`, gelesen als `from` oder `connection.from`) hat die Eigenschaften `key` (ihre zwei Anschlusspunkte, wie `list_connections` ihn angibt; parallele Adern oder Kabel zwischen denselben Punkten ergeben Zeilen mit demselben `key`, jede mit ihren eigenen Werten), `number`, `potential`, `from` und `to` (die Anschlusspunkte), `from_device`, `to_device`, `page` und `to_page` (wo ihr Quell- und ihr Zielende gezeichnet sind), `color`, `cross_section`, `cable`, `core`, `wire_type`, `harness` und `route_traced` (ihre Leiter sind von Ende zu Ende gezeichnet; sonst kann sich das Paar in einem Netz mit drei oder mehr Punkten allein aus der Reihenfolge der Seiten ergeben) sowie die Eigenschaften des Projekts und führt zum Symbol an ihrem Quellende; sie ergibt die Zeilen der Verbindungsliste. Eine Klemme (`"root": "terminal"`, gelesen als `strip` oder `terminal.strip`) ergibt eine Zeile je Verbindung an ihrer externen und internen Seite oder eine Zeile ohne Ziel, wenn nichts angeschlossen ist; sie hat die Eigenschaften `strip`, `terminal`, `side`, `side_code` (`external` oder `internal`, in jeder Sprache), `target`, `number`, `cable`, `core`, `color`, `cross_section` und `page` (des Ziels) und führt zu ihrem Symbol; sie ergibt die Zeilen des Klemmenanschlussplans. Ein Steckerstift (`"root": "plug_pin"`) hat `plug` und `pin` anstelle von `strip` und `terminal` und den `side_code` `socket` oder `pin`, und ein Anschlusspunkt eines Betriebsmittels (`"root": "connection_point"`) hat `device`, `point` und `function` (den Namen seines Symbols), `symbol` (dessen Schlüssel, in jeder Sprache) und keine `side`; sie ergeben die Zeilen des Stecker- und des Geräteanschlussplans. Eine Ader (`"root": "cable_core"`, gelesen als `core` oder `cable_core.core`) hat die Eigenschaften `cable`, `type`, `length` (des Kabels, eine Länge in Metern, leer, wenn nicht angegeben), `length_text` (wie der Bericht sie zeigt), `source`, `core`, `target`, `number`, `potential`, `cross_section` und `reserve` (wahr bei einer Ader, an der nichts angeschlossen ist; ihr `potential` ist `Reserve` in der Sprache des Berichts) und führt zum Symbol an ihrer Quelle; sie ergibt die Zeilen des Kabelanschlussplans.
**Ansichtsdefinitionen** (Roadmap 2.41, erster Schritt): ein Navigator, ein Baum oder eine Liste von Objekten als
Definition – die Betriebsmittel (weitere Arten von Objekten folgen), die ein Filter behält, Ebene für Ebene
gruppiert: nach der Struktur (`structure`), ein Betriebsmittel auch unter seinen weiteren Kennzeichen, nach dem Typ
(`type`) oder nach dem Wert eines Formats wie `{"format": "device.location"}`. Ohne Ebenen ist die Ansicht eine
Liste. `leaf` gibt den Titel eines Objekts an, `sorts` die Reihenfolge und `columns` weitere Texte, alle als
Formate; jede der `inputs` ist ein Text, der die Objekte behält, die ihn enthalten. Zwei Ansichten sind
eingebaut, `devices_by_structure` und `devices_by_type`, und Plugins können weitere mitbringen. `define_view`
speichert eine Ansicht im Projekt (eine gleichen Namens wird ersetzt, der Name einer eingebauten Ansicht wird
abgelehnt), und `delete_view` löscht eine; der Projektordner hält jede in einer eigenen Datei. `list_views` listet
alle Ansichten auf, und `run_view` zeigt eine Gruppe einer Ansicht, auch einer als JSON angegebenen, ohne sie zu
speichern: die Gruppen darunter mit der Anzahl ihrer Objekte und die Objekte direkt darin. Der `path` einer Gruppe,
als `group` angegeben, zeigt diese Gruppe; `inputs` und `work_area` schränken die Ansicht ein. Die Navigatoren des
Editors verwenden diese Definitionen noch nicht.
**Grafische Formulare**: Ein Berichtsformular des Klemmen-, Kabel- oder Steckerplans oder
der SPS-Zuordnung
kann auf seine grafische Form umschalten – die Leiste, gezeichnet mit einem Kasten je Klemme (Etagen markiert), Endhaltern
und Abschlussdeckeln, Brücken und den externen und internen Zielen mit
Potenzial, Funktionstext und verknüpftem Ort; oder jedes Kabel als Band mit seinen Adern
von Ende zu Ende (Potenzial, Verbindungsnummer, Reserveadern gestrichelt); der
Steckerplan als
Gehäuse mit Buchsen- und Stifthälfte je Pin; die SPS-Zuordnung als Modul je Karte,
bei dem die Eingänge von links hereinkommen und die Ausgänge nach rechts hinausgehen.
**Gezeichnete Formulare**: Jeder Bericht (auch die von Plugins) lässt sich mit einem
eigenen Formular zeichnen –
Grafik, die einmal je Seite gezeichnet wird, und eine Zeilenzeichnung, die für jede Zeile
wiederholt wird, nach unten für
Listen oder seitwärts (z. B. eine Klemme neben der anderen); seine Texte nehmen die
Spalten als
Platzhalter (`{Device tag}`, `{Part number}` …), `{report}` und die Platzhalter der
Schriftfelder. Der Formulareditor (*Berichtsformulare › Eigenes gezeichnetes Formular*)
beginnt mit der
Tabelle des Berichts und zeigt die Seite mit ihren echten Zeilen, während Linien,
Rechtecke und
Texte hinzugefügt und gezogen werden.

![Die grafische Form des Klemmenplans mit Endhaltern, Abschlussdeckeln und den Zielen jeder Klemme](../../images/terminal-diagram.png)

## Projektprüfung

Hilfsfunktionen ohne Hauptfunktion, doppelte Hauptfunktionen,
offene Anschlusspunkte, Unterbrechungspunkte ohne Gegenstück, Kurzschlüsse zwischen
Potenzialen, doppelte Klemmennummern / SPS-Adressen, Betriebsmittel ohne Artikel, mehr
Leiter
an einem Anschlusspunkt, als dessen Klemmstelle aufnimmt, oder Leiter, die dafür zu dünn
oder zu dick sind (Prüfung
*Leiter an Anschlüssen*, nach den Anschlusspunktdaten der Artikel, z. B. aus
EDZ-Dateien).
**Meldungsverwaltung** (im Sinne der Prüfschemata von EPLAN): Jede Meldung hat
einen Code je Art (`wires.3f9a1c`, in jeder Sprache derselbe) und einen Fingerabdruck je
Vorkommen. Ein Rechtsklick auf eine Meldung im Fenster Meldungen akzeptiert sie als
geprüft (ausgeblendet
und nicht gezählt, bis sie sich ändert), ändert die Stufe ihrer Art (Fehler, Warnung,
Hinweis, aus) oder schaltet ihre Prüfung ab; die Einstellungen (⚙) listen die Prüfungen,
geänderten
Stufen und akzeptierten Meldungen (mit Notiz, Benutzer, Datum und ob sie noch
gemeldet werden). Die Registerkarte filtert nach Stufe, Seite und Text und exportiert die
Meldungen als CSV.
Die Einstellungen werden mit dem Projekt gespeichert; die abgeschalteten Prüfungen und die
geänderten
Stufen werden als **Prüfschema**-Datei (JSON) zwischen Projekten ausgetauscht. Ein Prüfschema
ist ein Bibliothekselement des Projekts: je Prüfung, ob sie läuft, die Stufe ihrer Meldungen
und ihre Kategorie, je Meldungsart ihre Stufe; das Projekt verwendet eines davon, und die
Einstellungen ändern dieses. Die abgeschalteten Prüfungen und Stufen eines Projekts einer
früheren Version werden zu seinem Schema `project`, und eine Schemadatei wird in ein Schema
importiert. Befehle:
`list_checks`, `check_settings`, `set_check`, `set_message_level`, `accept_message`,
`list_check_schemes`, `define_check_scheme`, `use_check_scheme`, `delete_check_scheme`;
Werkzeuge `export_check_scheme`, `import_check_scheme`; `check` zeigt Codes und
Fingerabdrücke.

**Im Web-Editor** läuft die Prüfung in einem Worker neben der Seite, so dass die Seite
währenddessen bedienbar bleibt; *Abbrechen* neben *Projekt wird geprüft* in der Statusleiste
beendet sie sofort. Die angezeigten Ergebnisse sind dann die eines früheren Stands: Die Zahlen in
der Statusleiste und der Titel des Bereichs Meldungen tragen ein "?", der Bereich exportiert sie
nicht, und *Erneut prüfen* prüft das Projekt im jetzigen Stand. Nach dem Hinzufügen oder Löschen
von Seiten, Geräten oder Leitungen sind Meldungen, die auf eine Stelle zeigen, bis zur nächsten
Prüfung ausgeblendet. Auf jeder Plattform zeigen die Prüfeinstellungen, solange eine Prüfung läuft
oder nachdem sie abgebrochen wurde, nicht an, ob eine akzeptierte Meldung noch gemeldet wird.

**Prüfläufe mit Umfang**: *Teil des Projekts prüfen* im Fenster *Meldungen* prüft das gesamte
Projekt erneut und, solange die Meldungen von einem früheren Stand sind (die Prüfung wurde
abgebrochen oder läuft noch), auch diese Seite, die Auswahl oder nur die akzeptierten Meldungen:
Die Meldungen dieses Teils sind die des Projekts, wie es jetzt ist, die anderen bleiben bis zur
nächsten Prüfung des ganzen Projekts, wie sie waren. Das Werkzeug `check` nimmt denselben
Umfang: `pages`, `structure` (die Seiten eines Strukturknotens wie `=A1+L1` oder `==PRD`),
`device` (die Symbole eines Geräts oder die Kabeldefinitionen eines Kabels) oder `ids`
(Objekte), `entire_project` (das ganze Projekt unabhängig vom Umfang), `completed_only` (nur die
akzeptierten Meldungen: die noch gefundenen bleiben, die nicht mehr gefundenen des Umfangs
stehen unter `resolved`) und `scheme` (eine Prüfschemadatei oder ihr JSON nur für diesen Lauf).
Eine lokale Prüfung mit einem Einstieg für einige Seiten (`readability`) wird nur für die Seiten
des Umfangs berechnet; jede andere Prüfung läuft ganz und behält ihre Meldungen auf den Seiten
oder Objekten des Umfangs, eine Meldung ohne Seite gehört also nur zu einem Lauf über das ganze
Projekt.

**Seitennummern und Unterbrechungspunkte.** Die Prüfung *Mehrfach vergebene Seitennummern*
(`page_numbers`) warnt vor einer Seite, deren vollständigen Namen, Kennzeichnung und Nummer,
eine frühere Seite hat: Querverweise können die Seiten nicht unterscheiden. Seiten
verschiedener Kennzeichnungen dürfen eine Nummer teilen (`&EFS/1`, `&EMA/1`). Die
Prüfung *Richtungen der Unterbrechungspunkte* (`interruption_directions`) warnt, wenn
Unterbrechungspunkte von Seite zu Seite laufen, vor einem Punkt, der auf der ersten Seite
seines Namens als eingehend oder auf der letzten als ausgehend gesetzt ist, und vor einem,
dessen nächste (oder vorige) Seite des Namens keinen Punkt hat, der dort eingeht (ausgeht);
die Punkte der ersten Seite gelten als ausgehend und die der letzten als eingehend, wie auch
immer ihre Pfeile zeigen.
Unterbrechungspunkte ohne Gegenstelle und nicht definierte Symbole meldet die Prüfung
*Geräte und Anschlüsse*.

**Normen** (Prüfung `standards`): Ein Projekt kann seine Plotrahmen, 3D-Makros,
Seitenvorlagen und die Plotstiltabelle in einer geordneten Liste von Normen vor General
suchen (`set_standards`). Die Prüfung warnt, wenn ein Plotrahmen, den die Seiten verwenden,
aus einer Norm weiter unten in der Liste kommt als die erste, die
Elemente ihrer Art hat, damit kein Rahmen einer tieferen Norm aus Versehen genommen wird; ein
an eine Norm angeheftetes Element (`pin_library_item`), auch an General, ist gewollt und wird
nicht gemeldet.

**Lesbarkeit** (Prüfung `readability`, *Lesbarkeit der Seiten*): Die Schaltplan-,
Übersichts- und Grafikseiten werden gezeichnet, wie sie gedruckt werden, eine nach der
anderen, und die Prüfung warnt, wo ein Text eines Elements einen Text eines anderen
überdeckt (zwei Kennzeichenblöcke) oder auf einer Verbindung, einer Linie oder der Grafik
eines anderen Symbols liegt. Die Texte werden mit den Breiten des PDF-Exports gemessen,
von der Grundlinie bis zur Höhe der Großbuchstaben. Texte und Linien eines Elements
zählen nie gegeneinander: Ein Symbol zeichnet seine Anschlussbezeichnungen an seinen
Anschlüssen und seine Texte in sich mit Absicht. Die Meldung nennt das Element (sein
Kennzeichen oder seinen Text) und worauf es trifft: einen Text, ein Symbol, eine
Verbindung mit ihrer Nummer oder eine Linie mit ihrer Lage; ein Klick wählt das Element
aus.
