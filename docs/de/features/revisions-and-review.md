# Revisionen, Kommentierung und Änderungsmanagement

Revisionen mit gesperrten Seiten und markierten Änderungen, der Genehmigungsablauf, Baselines mit Vergleichen und Zusammenführen, Kommentare und Redlining sowie Änderungsanträge.

## Revisionen

Eine Revision speichert einen Schnappschuss aller Seiten und kann sie freigeben
(sperren); gesperrte Seiten sind schreibgeschützt. Änderungen seit der letzten
freigegebenen Revision (hinzugefügte / geänderte /
entfernte Symbole, Drähte, Texte, Grafiken, Bemaßungen, Bilder, Verbindungs- und
Kabeldefinitionen, T-Stücke, Regionen, Seiten und ihre Eigenschaften) werden aufgelistet, auf den Seiten
mit einem Revisionsdreieck markiert und in der *Revisionsübersicht* ausgewertet;
geänderte Elemente nennen die geänderten Eigenschaften mit altem und neuem Wert
(`Device tag: -K1 › -K2; Position`).

Eine Änderung, die freigegebene Seiten ändern würde (Umbenennen eines Geräts oder Kabels, einer
Kennung der Struktur, eine Tabellenzelle, ein Symbol auf einer Seite, die Buchstabencodes), wird
nicht einfach abgelehnt: Der Editor nennt die freigegebenen Seiten und bietet an, die nächste
Revision zu starten. Ja behält den Stand der freigegebenen Seiten (eine Seite, die ohne Revision
gesperrt ist, bekommt zuerst ihren Schnappschuss), startet die nächste Revision als Entwurf,
entsperrt nur die genannten Seiten und führt die Änderung aus, alles in einem Rückgängig-Schritt;
geben Sie die Revision danach wieder frei. Seiten, die ein Teilprojekt hält, sind aus einem
anderen Grund gesperrt und werden so nie entsperrt. In der Befehlszeile und in MCP nimmt jeder
Befehl, der das Projekt ändert, den Parameter `start_revision` für dieses Ja; ohne ihn nennt die
Ablehnung die Seiten und den Parameter.

## Freigabeablauf

Sind Genehmiger festgelegt (*Projektdaten › Revisionen… ›
Genehmigungsablauf*: Benutzernamen und die Anzahl der nötigen Genehmigungen), beginnt
eine neue Revision als Entwurf, wird zur Prüfung eingereicht, von den Genehmigern
genehmigt oder abgelehnt (festgehalten mit Benutzer, Datum und Notiz) und nach der
Genehmigung freigegeben. Seiten, die nach dem Einreichen in irgendeiner Weise geändert
wurden, blockieren die Freigabe, bis die Revision erneut eingereicht wird (frühere
Genehmigungen werden ungültig).

## Baselines und Vergleichen / Zusammenführen

Eine Baseline speichert das gesamte Projekt (Seiten, Betriebsmittel,
Artikel, Kabel, Schaltschrankaufbau, Einstellungen); die Freigabe einer Revision
speichert automatisch eine. *Projektdaten › Vergleichen und Baselines…* vergleicht das Projekt mit einer Baseline, den Seiten einer
Revision oder einer anderen Projektdatei: hinzugefügte / entfernte / geänderte Seiten
(mit den geänderten Elementen), Betriebsmittel, Artikel, Potenziale, Kabel, Kabelbäume,
Gehäuse, Klemmenleisten, Stecker, SPS-Karten und Abschnitte der Einstellungen.
Ausgewählte Unterschiede werden übernommen.

Die Befehle `compare_projects` und `verify_incoming` (Kommandozeile, MCP, die Registerkarte
Plugins) listen die Änderungen Objekt für Objekt nach der ID jedes Objekts: hinzugefügt,
entfernt, geändert und verschoben, mit jeder geänderten Eigenschaft und ihrem alten und
neuen Wert; ein umbenanntes Betriebsmittel ist geändert, nicht entfernt und hinzugefügt.
`verify_incoming` prüft ein eingehendes Projekt gegen eine Referenz (eine Baseline oder
ein anderes Projekt), ohne eines der beiden zu ändern: seine Änderungen, die Datenprüfung,
die Prüfbefunde, die die Referenz nicht hat, und die verletzten Planungsregeln.

## Kommentierung: Kommentare und Redlining

Kommentare an einer Seitenposition mit Status (offen, in
Arbeit, erledigt, abgelehnt), Autor, Datum und Antworten; Redline- (zu ändern) und
Greenline-Markierungen (geändert wie gebaut) als Linie, Rechteck, Revisionswolke oder
Text. Sie werden auf einer eigenen Ebene gezeichnet (auf dem Bildschirm sichtbar, nicht
in Exporten), in der Registerkarte *Kommentare* des Navigators aufgelistet und können
auch auf freigegebenen Seiten und auf Seiten angebracht werden, die ein anderer
Benutzer gesperrt hat. Auf dem Projektserver werden sie Datensatz für Datensatz ohne
Sperren zusammengeführt.
**PDF-Kommentare**, die ein Prüfer in einem PDF-Export angebracht hat (Acrobat oder ein
anderer Viewer: Notizen, Textfelder, Hervorhebungen, Formen, Antworten), werden in die
Kommentarebene importiert (*Kommentare › PDF-Kommentare importieren…*, Befehl
`import_pdf_comments`); Rechtecke und Linien werden zusätzlich zu Redline-Markierungen,
bereits importierte Kommentare werden übersprungen.

Der Name an Kommentaren, Antworten, Markierungen, Freigaben und neuen Revisionen, der
auch mit den Freigebenden verglichen wird, ist ein Name, den der Projektserver kennt
(der Benutzer des geöffneten gemeinsamen Projekts, auch bei abgelaufener Anmeldung,
der Aufrufer, den ein Server hinter Cloudflare Access nennt, der angemeldete Benutzer,
ein für den Server eingegebener Benutzername); ohne ihn der Name aus *Einstellungen ›
Allgemein* (auch Ersteller eines neuen Projekts), sonst der Name des Kontos dieses
Computers oder der Ersteller des Projekts. Ein dort gesetzter Name ändert den Namen,
mit dem Freigaben geprüft werden.

## Änderungsanträge

Anträge von innerhalb oder außerhalb des Projekts (Nummer, Titel,
Beschreibung, Antragsteller, Herkunft, Priorität, Status, betroffene Seiten und
Betriebsmittel, umsetzende Revision) mit verknüpften Kommentaren (*Projektdaten ›
Änderungsanträge…*). Austausch mit anderen Systemen als CSV
(`Number;Title;Description;Requester;Origin;Date;Priority;
Status;Pages;Devices;Revision`) oder JSON; der Import aktualisiert Anträge mit
bekannter Nummer.
