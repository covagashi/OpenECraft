# Beleuchtungsberechnung

Das Licht der Leuchten in den Räumen eines Grundrisses berechnen: die Beleuchtungsstärke auf der Nutzebene als Karte, das Leuchtenfeld, das ein Raum braucht, und ein Bericht darüber, was jeder Raum fordert und erreicht.

## Was berechnet wird

Die Berechnung nimmt die Räume so, wie das [Layout](panel-layout.md) sie hat: ihre
Grundrisse, Höhen und Innenwände und die Leuchten, die darin platziert sind. Nichts
wird ein zweites Mal gezeichnet.

- **Leuchten**: die Elemente eines Raums, deren Artikel eine Leuchte der
  Gebäudeinstallation ist. Eine an der Decke kann von ihr abgehängt und gedreht
  werden; ihr Licht ist die Lichtverteilung ihres Artikels
  ([Lichtverteilungen](#lichtverteilungen)).
- **Nutzebene**: die Beleuchtungsstärke wird an den Punkten eines Rasters auf der
  Nutzebene des Raums berechnet, ohne einen Streifen entlang der Wände. Der Abstand
  der Punkte folgt der Größe des Raums (0,2 m in einem Raum von 1 m, 1 m in einem von
  10 m).
- **Direktes Licht**: das Licht jeder Leuchte erreicht jeden Punkt nach dem
  quadratischen Abstandsgesetz, mit der Lichtstärke, die ihre Lichtverteilung in
  dieser Richtung hat; Wände schatten es ab.
- **Reflektiertes Licht**: Decke, Wände und Boden werden in Teilflächen geteilt, die
  das Licht, das sie bekommen, nach ihrem Reflexionsgrad weitergeben, bis nichts mehr
  weiterzugeben ist. Eine Innenwand hält das Licht auf ihrer Seite.
- **Möbel**: Schreibtische, Regale, Trennwände und Maschinen sind Quader, die das
  Licht abschatten und reflektieren; die Schränke, die in einem Raum stehen, sind solche
  Quader, ohne noch einmal gezeichnet zu werden. Ein Punkt der Nutzebene in einem
  Quader, der durch sie hindurch steht, gehört nicht zur Ebene
  ([Möbel und Bereiche der Sehaufgabe](#möbel-und-bereiche-der-sehaufgabe)).
- **Bereiche der Sehaufgabe**: Rechtecke in einer Höhe, auf denen das Licht an eigenen
  Punkten berechnet wird und erreichen muss, was dort getan wird.
- **Blendung**: die vereinheitlichte Blendungsbewertung (UGR) der Leuchten, an den
  Augen der Beobachter eines Raums oder an angenommenen Sitzplätzen
  ([Blendung](#blendung)).
- **Tageslicht**: eine eigene Szene, der Tageslichtquotient: was ein bedeckter Himmel
  der Nutzebene durch die Fenster gibt, die Leuchten aus; und die Räume mit ihren
  Leuchten und dem Tageslicht zusammen.
- **Sonne und Himmel zu einem Zeitpunkt**: das Tageslicht in Lux an einem Tag, zu
  einer Uhrzeit und unter klarem, teilweise bewölktem oder bedecktem Himmel, mit der
  Sonne dort, wo der Ort des Grundstücks sie hinstellt, und den Sonnenflecken, die sie
  wirft.
- **Sonnenschutz**: ein Fenster hat einen Sonnenschutz aus Stoff oder aus Lamellen,
  so weit heruntergelassen, wie er ist; zu einem Zeitpunkt nimmt er dem Teil, den er
  bedeckt, Sonne und Himmel und streut in den Raum, was er durchlässt.
- **Ein Wetterjahr**: das Tageslicht eines Raums in jeder Stunde eines Jahres an seinem
  Ort: die Tageslichtautonomie, die zu dunklen und zu hellen Stunden und die
  Sonnenstunden.
- **Ergebnis**: der Wartungswert der Beleuchtungsstärke im Mittel, am dunkelsten und
  am hellsten Punkt, die Gleichmäßigkeit (dunkelster Punkt durch Mittel), die
  Beleuchtungsstärke der Wände und der Decke, der Lichtstrom, die Leistung und die
  Leistung je Fläche.

Das Ergebnis ist eine Planungshilfe, kein Nachweis nach einer Norm: der Wartungswert
der Beleuchtungsstärke des Raums mit seinen Möbeln, ohne Tageslicht.

## Lichtverteilungen

Ein Artikel nimmt die Lichtverteilung, die sein Hersteller veröffentlicht, als
EULUMDAT-Datei (`.ldt`) oder IES-Datei (`.ies`) in der Registerkarte *Grafik* des
[Artikeleditors](parts.md), der sie als Polardiagramm mit ihrem Lichtstrom zeigt. Sie
wird mit dem Artikel gespeichert, im Projekt und auf dem Artikelserver. Die generischen
Leuchten des Katalogs haben eine.

| Der Artikel hat | Die Berechnung verwendet |
| --- | --- |
| Eine Lichtverteilung | Die Lichtstärken der Datei, mit der Leuchte gedreht |
| Nur einen Lichtstrom (`Luminous flux: 3600 lm` in seinen technischen Daten) | Eine matte Fläche, die mit diesem Lichtstrom nach unten strahlt; die Ergebnisse nennen sie als geschätzt |
| Keines von beiden | Nichts: die Leuchte bleibt dunkel, und die Prüfung nennt sie |

## Die Eingaben eines Raums

| Eingabe | Bedeutung | Vorgabe |
| --- | --- | --- |
| *Nutzung* | Wofür der Raum da ist: Büro, Besprechungsraum, Korridor, Werkstatt, Wohnzimmer und andere, jede mit der Beleuchtungsstärke und der Gleichmäßigkeit, die sie fordert (`list_lighting_uses`) | Keine |
| *Geforderte Beleuchtungsstärke*, *Geforderte Gleichmäßigkeit* | Eingegebene Werte gehen denen der Nutzung vor | Die der Nutzung |
| *Nutzebene* | Höhe über dem Boden | 750 mm |
| *Randzone* | Streifen entlang der Wände, der nicht zur Nutzebene gehört | 500 mm |
| Reflexionsgrade | Der Decke, der Wände und des Bodens | 0,7, 0,5, 0,2 |
| *Wartungsfaktor* | Der Anteil des Lichts, der mit gealterten Lampen und verschmutzten Flächen bleibt | 0,8 |
| *Grenzwert der Blendungsbewertung* | Größte zulässige Blendungsbewertung (UGR), 10 bis 40 | Der der Nutzung |

Die Werte der Nutzungen sind die für Arbeitsstätten üblicherweise aus EN 12464-1
veröffentlichten (ein Büro 500 lx mit einer Gleichmäßigkeit von 0,6, ein Korridor
100 lx mit 0,4) und übliche Richtwerte für Wohnungen.

Die Nutzungen von Arbeitsstätten nennen auch die größte zulässige Blendungsbewertung
(ein Büro UGR 19, ein Korridor UGR 28).

## Möbel und Bereiche der Sehaufgabe

*Beleuchtung › Möbel* stellt ein Möbelstück in den gewählten Raum; *Beleuchtungsdaten*
bietet dasselbe unter *Möbel und Bereiche der Sehaufgabe*.

| Art | Breite × Tiefe × Höhe | Reflexionsgrad |
| --- | --- | --- |
| *Schreibtisch* (`desk`) | 1600 × 800 × 750 mm | 0,5 |
| *Regal* (`shelf`) | 1000 × 400 × 2000 mm | 0,5 |
| *Trennwand* (`partition`) | 1600 × 60 × 1600 mm | 0,5 |
| *Maschine* (`machine`) | 2000 × 1000 × 1800 mm | 0,3 |

Ein Möbelstück ist ein Quader. Name, Platz, Drehung, Größe, Höhe über dem Boden (ein
Regal an einer Wand) und Reflexionsgrad werden in *Beleuchtungsdaten* eingestellt, und
in der Beleuchtungsansicht wird es an seinen Platz gezogen. Es schattet das Licht der
Leuchten und das von den Flächen reflektierte Licht ab, und seine Seiten reflektieren
selbst Licht.

*Beleuchtung › Sehaufgabe* fügt einen Bereich der Sehaufgabe hinzu: ein Rechteck, auf
dem das Licht an eigenen Punkten berechnet wird. Ist ein Möbelstück gewählt, liegt er
auf dessen Oberseite und wandert, dreht und hebt sich mit ihm. Ein Bereich der
Sehaufgabe muss die Beleuchtungsstärke und die Gleichmäßigkeit seiner Nutzung
erreichen, oder eingegebene Werte, oder die seines Raums. Der Streifen von 500 mm
darum muss die nächstniedrigere Stufe erreichen, mit einer Gleichmäßigkeit von 0,4.

| Bereich der Sehaufgabe | Streifen darum |
| --- | --- |
| 750 lx und mehr | 500 lx |
| 500 lx | 300 lx |
| 300 lx | 200 lx |
| 200 lx | 150 lx |
| Weniger | Derselbe Wert |

Ein Klick auf das Gewählte wählt, was darunter liegt: den Schreibtisch unter seinem
Bereich der Sehaufgabe. *Löschen* nimmt das gewählte Möbelstück oder den gewählten
Bereich der Sehaufgabe aus seinem Raum.

## Blendung

Die Blendung der Leuchten wird mit der vereinheitlichten Blendungsbewertung (UGR,
CIE 117) bewertet: die Leuchtdichte jeder Leuchte, wie ein Beobachter sie sieht, ihre
Größe im Gesichtsfeld und wie weit sie von der Blickrichtung entfernt liegt
(Positionsindex nach Guth), gegen die Leuchtdichte des Hintergrunds, die das
reflektierte Licht des Raums den Augen gibt.

*Beleuchtung › Beobachter* setzt einen Beobachter in den gewählten Raum: ein Platz, die
Augenhöhe (1200 mm sitzend, 1700 mm stehend) und die Blickrichtung, eingestellt in
*Beleuchtungsdaten* und gezogen in der Beleuchtungsansicht, die die Bewertung unter
jeden Beobachter schreibt. Ein Raum ohne Beobachter wird an angenommenen Sitzplätzen
bewertet: in einem Raster von 1,5 m, sitzend, mit Blick entlang beider Achsen des
Raums. *Beleuchtung › Blendung* zeigt sie, jeweils in der Blickrichtung, in der die
Leuchten am stärksten blenden. Die Bewertung eines Raums ist die seines schlechtesten
Sitzplatzes; sie muss den Grenzwert der Nutzung einhalten oder den für den Raum
eingegebenen *Grenzwert der Blendungsbewertung*.

| Was | Wie es zählt |
| --- | --- |
| Leuchtdichte einer Leuchte | Ihre Lichtstärke zu den Augen durch die von dort gesehene leuchtende Fläche, im Neuzustand: ohne den Wartungsfaktor |
| Eine lange oder nahe Leuchte | Teil für Teil |
| Eine Leuchte hinter Möbeln oder einer Wand | Gar nicht |
| Gesichtsfeld | Leuchten vor und über den Augen, so weit zur Seite und nach oben, wie der Positionsindex reicht |
| Hintergrund | Das Licht, das die Flächen zu den Augen reflektieren, in Blickrichtung |

| Ein Raum wird nicht bewertet, wenn | Warum |
| --- | --- |
| Eine Leuchte keine Lichtverteilung oder keine leuchtende Fläche hat: eine aus ihrem Lichtstrom berechnete, eine, die dunkel bleibt, eine an einer Wand | Ihre Leuchtdichte ist nicht bekannt |
| Eine leuchtende Fläche unter 0,005 m² oder über 1,5 m² liegt | Für solche Quellen ist die Bewertung nicht gedacht |
| Eine Leuchte weniger als ein Zehntel ihres Lichts nach unten sendet | Licht über die Decke wird so nicht bewertet |
| Kein Licht zu den Augen reflektiert wird | Es gibt keinen Hintergrund, gegen den die Leuchten gehalten werden |

Die Bewertung ist eine Planungshilfe wie die Beleuchtungsstärke: berechnet für die
gegebenen Plätze und Richtungen, nicht aus der Tabelle eines Herstellers genommen.

## Notbeleuchtung

Fällt das Netz aus, beleuchten nur die Leuchten die Räume, die im Notbetrieb leuchten.
Die Berechnung nimmt, was sie direkt auf den Boden geben, 20 mm darüber und ohne das
Licht, das die Flächen reflektieren, und hält es gegen das Geforderte:

| Wo | Gefordert | Berechnet an |
| --- | --- | --- |
| Rettungsweg | 1 lx auf seiner Mittellinie und 0.5 lx auf seinem Mittelstreifen, halb so breit wie der Weg; der hellste Punkt höchstens das 40-Fache des dunkelsten | Punkten alle 250 mm entlang des Wegs, Raum für Raum |
| Antipanikbereich | 0.5 lx auf dem Boden ohne einen Rand von 500 mm; der hellste Punkt höchstens das 40-Fache des dunkelsten | Den Punkten des Raums |
| Arbeitsplatz mit besonderer Gefährdung | Ein Zehntel der Beleuchtungsstärke seiner Nutzung, mindestens 15 lx, mit einer Gleichmäßigkeit von 0.1 | Den Punkten des Bereichs der Sehaufgabe |

Die Werte sind allgemein veröffentlichte. Das Ergebnis ist eine Planungshilfe, kein
Nachweis nach einer Norm.

| Eine Leuchte leuchtet im Notbetrieb, wenn | Mit |
| --- | --- |
| Ihr Artikel `Emergency luminous flux: 250 lm` oder `Emergency luminous flux: 10 %` in seinen technischen Daten hat | Diesem Lichtstrom oder diesem Anteil des eigenen |
| Sie einen *Notlichtbaustein* in *Beleuchtungsdaten* hat | Dem dort eingegebenen Lichtstrom, unabhängig davon, was ihr Artikel sagt |

Eine Notleuchte, eine Leuchte, deren Plansymbol die Notleuchte ist, ist dunkel, solange
das Netz da ist, und zählt in der üblichen Berechnung nicht. Eine Leuchte mit
Notlichtbaustein zählt in beiden.

*Beleuchtung › Rettungsweg* fügt der Etage des gewählten Raums einen Weg hinzu, von der
Mitte des Raums zu seiner Tür. In der Beleuchtungsansicht gewählt, zeigt er seine
Punkte: sie werden gezogen, ein Doppelklick auf den Weg fügt einen hinzu, und
*Beleuchtungsdaten* hat seinen Namen, seine Breite (500 bis 2000 mm) und seine Punkte.
Ein Weg führt durch Räume und Türen zu seinem Ausgang, seinem letzten Punkt. Innerhalb
von 2 m des Ausgangs, jedes Knicks und jeder Tür, durch die der Weg führt, muss eine
Notleuchte hängen; die Ansicht markiert die Stellen ohne eine und den dunkelsten Punkt
eines Wegs, der das Geforderte nicht erreicht.

*Antipanikbereich* unter den Eingaben eines Raums und *Arbeitsplatz mit besonderer
Gefährdung* im Formular eines Bereichs der Sehaufgabe fordern ihre Werte.
*Beleuchtung › Notbetrieb* zeigt die Räume im Notbetrieb, auf einer eigenen Skala von
0.2 bis 100 lx.

## Tageslicht

Bei Tag bekommen die Räume ihr Licht durch ihre Fenster. Die Szene
*Tageslichtquotient* berechnet, was ein bedeckter Himmel der Nutzebene gibt, die
Leuchten aus, in Prozent des Lichts auf freiem Feld unter demselben Himmel: den
Tageslichtquotienten. Er hängt nicht vom Ort, von der Zeit oder von der Richtung ab,
in die die Fenster zeigen.

- Tageslicht kommt durch die Fenster in den Außenwänden eines Raums und durch die
  Dachfenster über ihm herein. Ein Fenster in einer Wand zu einem anderen Raum
  derselben Etage lässt keines herein.
- Ein Punkt bekommt das Licht des Teils des Himmels, den er durch jedes Fenster sieht,
  das Licht, das der Boden draußen zurückwirft (er reflektiert 0,2 dessen, was er
  bekommt), und das Licht, das Decke, Wände, Boden und Möbel reflektieren. Möbel
  verschatten die Fenster.
- Glas reflektiert weniger als die Wand, in der es liegt, bei Tag und unter den
  Leuchten.
- Die Öffnung eines Fensters ist so tief, wie die Außenwände seines Raums dick sind,
  300 mm ohne Angabe (*Außenwände* unter den Eingaben des Raums); ein Dachfenster liegt
  so tief, wie sein Dach dick ist. Eine tiefe Öffnung verdeckt den Punkten neben ihr
  einen Teil des Himmels.
- Die Gebäude des Grundstücks stehen um den Raum: die Außenwände und die Oberseiten der
  anderen Räume und die Dächer mit ihren Überständen, auch die des eigenen Gebäudes.
  Sie verdecken den Himmel und werfen 0,3 des Lichts zurück, das sie bekommen, und der
  Boden an ihrem Fuß ist dunkler.

| Ein Fenster lässt durch | Woher |
| --- | --- |
| Den Lichttransmissionsgrad seines Glases, 0,7 ohne Angabe | *Beleuchtungsdaten* seines Raums oder `Light transmittance: 80 %` in den technischen Daten seines Artikels |
| Abzüglich des Anteils von Rahmen und Sprossen, 0,3 ohne Angabe | *Beleuchtungsdaten* oder `Frame share: 20 %` in den technischen Daten seines Artikels |
| Abzüglich der Verschmutzung des Glases, 0,9 ohne Angabe | *Verschmutzung des Glases* unter den Eingaben des Raums |

Ein Raum fordert den Tageslichtquotienten seiner Nutzung – 2 %, wo gearbeitet wird,
1,5 % in einem Wohnzimmer, 1 % in einem Schlafzimmer, keinen in Korridoren und Lagern
– oder den, der als *Tageslichtquotient* unter seinen Eingaben eingetragen ist. Er hat
ihn, wenn die Hälfte der Nutzebene ihn erreicht: es zählt der Median, nicht das
Mittel, das ein heller Streifen an den Fenstern anhebt.

Das Grundstück kann angeben, was der Himmel an seinem Ort gibt: den *Median der
Beleuchtungsstärke im Freien*, die Beleuchtungsstärke unter offenem Himmel, die die
Hälfte der Tageslichtstunden eines Jahres erreicht, aus den Klimadaten des Orts. Ein
Raum, dessen Nutzung Tageslicht verlangt, fordert dann den Tageslichtquotienten, der
bei ihr 300 lx ergibt – 2,2 % bei 13 900 lx –, und ein für den Raum eingetragener
Tageslichtquotient bleibt.

Bäume, die Gebäude außerhalb des Grundstücks und das Gelände um es herum sind nicht
Teil der Berechnung. Die geforderten Werte sind üblicherweise veröffentlichte. Das
Ergebnis ist eine Planungshilfe, kein Nachweis nach einer Norm.

*Beleuchtung › Tageslichtquotient* zeigt die Räume bei Tag, auf einer eigenen Skala
von 0.2 bis 20 %.

*Beleuchtung › Mit Tageslicht* zeigt die Räume mit ihren Leuchten und dem Tageslicht
zusammen: die Beleuchtungsstärke der Leuchten und, an jedem Punkt, seinen
Tageslichtquotienten von der *Beleuchtungsstärke im Freien* des Grundstücks, 10 000 lx
unter bedecktem Himmel ohne Angabe. Die Blendungsbewertung und die Bereiche der
Sehaufgabe bleiben die der Leuchten allein und werden in dieser Szene nicht gezeigt.

*Beleuchtung › Zu einem Zeitpunkt* zeigt die Räume bei Tag zu einem Zeitpunkt: einem
Tag des Jahres, einer Uhrzeit und einem Himmel, in Lux auf einer eigenen Skala bis
50 000 lx. Die Sonne steht dort, wo Ort und Zeitpunkt sie hinstellen – die Breite, die
Länge und der Norden des Bezugspunkts des Grundstücks (*Bezugspunkt*) –, und scheint
als Strahl durch die Fenster: Die Sonnenflecken auf Boden und Wänden sind im Plan und
in 3D umrandet, und die Laibungen der Öffnungen, die Gebäude und die Dächer des
Grundstücks beschatten sie.

- *Beleuchtung › Zeitpunkt* legt den Monat, den Tag, die Uhrzeit – ein Schieberegler
  durch den Tag – und den Himmel fest und sagt, wie hoch die Sonne steht, in welcher
  Richtung und wann sie auf- und untergeht. Die Uhren gehen in der Zeitzone der Länge;
  mit *Eingegeben* wird eingegeben, was sie der UTC vorausgehen, die Sommerzeit
  eingerechnet.
- Der Himmel ist klar, teilweise bewölkt oder bedeckt: die allgemeinen CIE-Normhimmel
  12 und 7 und der bedeckte Normhimmel, so hell, wie die Tageslichtverfügbarkeit der
  IES sie für die Sonnenhöhe angibt. Ein klarer Himmel ist um die Sonne am hellsten.
- Glas lässt umso weniger Licht durch, je flacher es einfällt; der Boden und die
  Flächen im Freien werfen zurück, was Sonne und Himmel ihnen geben.
- *Beleuchtungsdaten* sagt für den gewählten Raum, was er zum Zeitpunkt hat und wie
  viele Stunden dieses Tags die Sonne in ihn scheint; das Blatt des Raums im Bericht
  hat einen Hinweis dazu, sobald der Zeitpunkt festgelegt wurde.

Ohne Breite und Länge lässt sich die Sonne nicht einordnen: Die Szene bleibt leer, und
die Prüfung *Tageslicht* sagt es, sobald der Zeitpunkt festgelegt wurde. Die Flecken
sind so umrandet, wie die Fenster sie werfen: Möbel im Raum schneiden sie nicht. Der
Dunst eines Orts, ziehende Wolken und das Wetter eines Jahres gehören nicht zu einem
Zeitpunkt.

Ein Fenster zum Himmel kann einen **Sonnenschutz** haben: *Beleuchtungsdaten* listet
unter *Sonnenschutz* die Fenster des gewählten Raums, jedes mit einem üblichen
Sonnenschutz zur Auswahl – ein Screen-Gewebe, ein lichtdurchlässiges Rollo, ein
Verdunkelungsrollo, eine Jalousie mit 25-mm-Lamellen, ein Raffstore mit
80-mm-Lamellen – und seinen Werten, und *Beleuchtung › Sonnenschutz* gibt allen
Fenstern des Raums einen, lässt sie ganz oder halb herunter, zieht sie hoch oder
entfernt sie.

- Ein Sonnenschutz wird von der Oberkante seines Fensters um einen Anteil der Höhe
  heruntergelassen; der Teil darunter bleibt offen.
- Ein *Stoff* lässt einen Anteil des Lichts durch (*Transmissionsgrad*); der Anteil,
  der *Öffnungen* sind, geht geradeaus weiter, und die Sonne mit ihm, der Rest wird
  gestreut, halb nach oben und halb nach unten.
- *Lamellen* haben eine Breite, einen Abstand, eine *Neigung* – 0° flach, 90°
  geschlossen mit der äußeren Kante unten – und einen *Reflexionsgrad*. Licht, das
  zwischen zwei Lamellen hindurchgeht, geht geradeaus weiter: Flache Lamellen von
  25 mm im Abstand von 20 mm lassen die Sonne unter 39° durch und darüber keine. Was
  eine Lamelle aufhält, reflektiert sie, zur Lamelle darüber oder darunter und von
  dort in den Raum: Die Sonne von oben geht nach oben an die Decke.
- Die Sonnenflecken enden dort, wo ein Sonnenschutz beginnt, der keine Sonne
  durchlässt, und der heruntergelassene Sonnenschutz ist im Plan entlang seiner
  Fenster und in 3D vor ihnen gezeichnet.

Der Sonnenschutz gehört zum Tageslicht zu einem Zeitpunkt und über ein Jahr: Der
Tageslichtquotient, die Räume mit ihren Leuchten und dem Tageslicht zusammen und die
Sonnenstunden sind die der Fenster ohne ihn. Ein Sonnenschutz gilt als in der
Innenseite seines Fensters liegend, auf welcher Seite des Glases er auch ist, und
gewölbte oder gelochte Lamellen werden nicht von flachen unterschieden.

Die **Blendung durch die Fenster** wird zum Zeitpunkt des Grundstücks und über das Jahr
bewertet, an den Beobachtern eines Raums oder, ohne solche, an seinen angenommenen
Sitzplätzen – diese blicken entlang beider Achsen des Raums, in beide Richtungen –, und
die ungünstigste Blickrichtung zählt. Das Maß ist die
Tageslicht-Blendungswahrscheinlichkeit (DGP) nach Wienold und Christoffersen: der Anteil der Menschen, die der Blick
stört, aus der Beleuchtungsstärke an den Augen und aus der Leuchtdichte, der Größe und
der Lage im Gesichtsfeld jeder Blendquelle – der Stücke der Fenster mit dem Himmel, dem
Boden und dem, was draußen dahinter steht, eines Sonnenschutzes, der sie bedeckt, und
der Sonne, wo sie zu sehen ist.

- *Beleuchtungsdaten* zeigt die Wahrscheinlichkeit am ungünstigsten Sitzplatz des Raums
  zum Zeitpunkt und die eines Beobachters, mit ihrer Empfindung: *nicht wahrnehmbar*
  bis 0,35, *wahrnehmbar* bis 0,40, *störend* bis 0,45, *unerträglich* darüber. Die
  Beleuchtungsansicht schreibt sie unter jeden Beobachter, und das Blatt des Raums im
  Bericht hat einen Hinweis darauf.
- Über das Jahr zählt an jedem Sitzplatz der Anteil der Nutzungsstunden mit störender
  Blendung – einer Wahrscheinlichkeit über 0,40. Die Wahrscheinlichkeit einer Stunde
  kommt aus der Beleuchtungsstärke an den Augen allein (der vereinfachten Form derselben
  Autoren) oder, wo die Sonne zu sehen ist, mit der Sonne als Blendquelle.
- Ein heruntergelassener Sonnenschutz senkt sie: Durch ein Gewebe ohne Öffnungen ist
  keine Sonne zu sehen, und weniger Licht erreicht die Augen.

Wie bei den Leuchten sind die Fenster neu, ohne den Schmutz auf dem Glas; die Flächen
des Raums zählen im Licht an den Augen, sind aber keine Blendquellen.

Ein **Wetterjahr** sagt, was das Tageslicht einem Raum über alle seine Nutzungsstunden
gibt. *Beleuchtung › Wetter* und der Bereich *Tageslicht über das Jahr* lesen eine
Wetterdatei (EPW) des Ortes – die Strahlung der Sonne und des Himmels in jeder der
8760 Stunden eines Jahres – oder stellen mit *Typische Tage* für den Ort des
Grundstücks ein Jahr aus klaren, teilweise bewölkten und bedeckten Tagen zusammen:
genug, um Räume und Fenster zu vergleichen, wo keine Datei zur Hand ist, nicht das
Wetter des Ortes. Die Beleuchtungsstärke, die die Hälfte der Tageslichtstunden des
Jahres erreicht, wird der *Median der Beleuchtungsstärke im Freien* des Grundstücks.

- Der Himmel jeder Stunde folgt der Sonne und den Wolken dieser Stunde (der
  Allwetterhimmel nach Perez). Der Raum wird einmal für jedes von 145 Himmelsfeldern
  berechnet, und jede Stunde wird aus ihnen zusammengesetzt, mit der Sonne dort, wo
  sie steht.
- Die *Tageslichtautonomie* ist der Anteil der Nutzungsstunden, in denen das
  Tageslicht allein die geforderte Beleuchtungsstärke erreicht: an jedem Punkt der
  Nutzebene als Karte (*Beleuchtung › Tageslichtautonomie*), im Mittel über die Ebene
  und als Anteil der Ebene, auf dem sie mindestens die Hälfte der Stunden beträgt.
- Die Nutzungsstunden folgen der Nutzung des Raums: ein Büro von 8 bis 18 Uhr an fünf
  Tagen der Woche, ein Klassenraum von 8 bis 16 Uhr, ein Verkaufsraum von 9 bis 20 Uhr
  an sechs Tagen.
- *Zu dunkel* und *Zu hell* sind die Anteile der Nutzungsstunden mit weniger als
  100 lx und mit mehr als 3000 lx Tageslicht auf der Nutzebene.
- *Beleuchtung › Sonnenstunden* zeigt die Stunden des Jahres, in denen die Sonne auf
  jeden Punkt der Nutzebene scheint, bei hochgezogenem Sonnenschutz.
- Über das Jahr ist der Sonnenschutz eines Raums in den Stunden, in denen die Sonne
  auf seine Nutzebene scheint, wie eingestellt und in den anderen hochgezogen; mit
  *Sonnenschutz über das Jahr › Ganzjährig wie eingestellt* in *Beleuchtungsdaten*
  bleibt er wie eingestellt.
- Der Bereich *Tageslicht über das Jahr* listet die Räume mit diesen Werten und zeigt
  jede Stunde des Jahres des gewählten Raums: die Tage von links nach rechts, die
  Stunden jedes Tages von unten nach oben, in den Farben der Beleuchtungsstärke.
- *Blendung* in diesem Bereich und *Stunden mit Blendung durch die Fenster* in
  *Beleuchtungsdaten* geben den Anteil der Nutzungsstunden mit störender Blendung am
  Sitzplatz mit dem größten.

Das Jahr eines Raums dauert einige Sekunden. Es wird im Hintergrund berechnet – im
Browser Schritt für Schritt, mit dem Fortschritt im Bereich und in der Statusleiste –
und bleibt, bis sich der Raum am Tag, sein Sonnenschutz, seine Nutzung oder das Wetter
ändern; die Leuchten ändern es nicht. Der Bericht hat keine Zeilen des Jahres:
`calculate_daylight_year` liefert seine Werte.

## Der Arbeitsbereich Beleuchtung

*Werkzeuge › Beleuchtung* öffnet den Arbeitsbereich *Beleuchtung* mit seiner
Registerkarte ([Benutzeroberfläche](../user-interface.md)).

- Die *Beleuchtungsansicht* zeigt die Räume einer Etage mit ihren Leuchten und der
  Beleuchtungsstärke als Farbbänder, Isolinien und Werte; *3D* zeigt die Räume mit der
  Beleuchtungsstärke ihrer Decken, Wände und Böden. Eine Leuchte an der Decke wird an
  ihren neuen Platz gezogen, und die Karte folgt.
- *Beleuchtungsdaten* enthält die Eingaben des gewählten Raums oder den Platz, die
  Abhängung und die Drehung der gewählten Leuchte.
- *Beleuchtungsergebnisse* listet die Räume mit dem, was gefordert und erreicht ist.
- Möbel und Bereiche der Sehaufgabe werden im Plan und in 3D gezeichnet und wie die
  Leuchten gewählt und gezogen; ein Bereich der Sehaufgabe zeigt seine mittlere
  Beleuchtungsstärke, und *Beleuchtungsergebnisse* listet die Bereiche der Sehaufgabe
  unter ihren Räumen.
- Beobachter werden im Plan mit ihrer Blickrichtung und ihrer Blendungsbewertung
  gezeichnet und in 3D in ihrer Augenhöhe; *Beleuchtungsergebnisse* hat die Bewertung
  jedes Raums in der Spalte *UGR* und listet die Beobachter unter ihren Räumen.
- Rettungswege liegen über den Räumen ihrer Etage mit ihrem Namen, der
  Beleuchtungsstärke an ihrem dunkelsten Punkt und der größten durch die kleinste;
  *Beleuchtungsergebnisse* listet die Rettungswege, die Antipanikbereiche und die
  Arbeitsplätze mit besonderer Gefährdung unter den Räumen.
- *Beleuchtungsdaten* listet die Fenster des gewählten Raums mit ihrem Glas und ihrem
  Rahmen; *Beleuchtungsergebnisse* listet den Tageslichtquotienten der Räume, die
  einen fordern, unter der Notbeleuchtung. Ist nichts gewählt, enthält
  *Beleuchtungsdaten* das Tageslicht des Grundstücks: die *Beleuchtungsstärke im
  Freien* und den *Median der Beleuchtungsstärke im Freien*.
- *Tageslicht über das Jahr* enthält das Wetterjahr des Grundstücks und listet die
  Räume mit ihrer Tageslichtautonomie, ihren zu dunklen und zu hellen Stunden und
  ihren Sonnenstunden; die Gruppe *Jahr* der Registerkarte zeigt die beiden Karten des
  Jahres und öffnet den Bereich.

Die Räume werden im Hintergrund berechnet, sobald sie sich ändern.

## Ein Leuchtenfeld

Ist ein Raum gewählt, bietet *Beleuchtungsdaten* unter *Leuchtenfeld* die Leuchten für
die Decke an. *Anordnen* setzt das kleinste regelmäßige Feld der gewählten Leuchte, das
die geforderte Beleuchtungsstärke erreicht, an die Decke, in einem Rückgängig-Schritt.
Die Anzahl wird durch Berechnen von Feldern aus Reihen und Spalten gefunden, nicht aus
einer Tabelle. Die Leuchten, die dort hängen, machen dem Feld Platz oder bleiben und
zählen mit *Leuchten an der Decke behalten* mit.

## Bericht und Export

| Ausgabe | Wo | Inhalt |
| --- | --- | --- |
| Bericht *Beleuchtung der Räume (Beleuchtungsstärke)* (`lighting`) | Fenster *Berichte*, eine Berichtsseite, `report` | Eine Zeile je Raum: Nutzung, geforderte Werte, mittlere und kleinste Beleuchtungsstärke, Gleichmäßigkeit, Leuchten, Lichtstrom, Leistung, Leistung je Fläche und ob der Raum erreicht, was er fordert |
| Export *Beleuchtungsbericht* als PDF (`lighting_report_pdf`) | *Datei › Export*, `export` | Eine Seite je Raum: der Grundriss mit der Karte, ihren Werten und ihrer Legende, die Ergebnisse, die Grundlagen der Berechnung, die Leuchten mit ihren Artikeln und der Hinweis, dass es eine Planungshilfe ist |
| Export *Beleuchtungsbericht* als SVG (`lighting_report`) | *Datei › Export*, `export` | Dieselben Blätter untereinander in einer Zeichnung |
| Export *Räume und Leuchten für DIALux und Relux* als STF (`lighting_stf`) | *Datei › Export*, `export` | Die Räume mit Umriss, Höhe, Nutzebene, Türen und Fenstern und die Leuchten an ihren Plätzen, gedreht wie hier; ein Abschnitt je Leuchtenart mit Hersteller, Bestellnummer, Größe, Leistung und Lichtstrom |
| Export *Räume und Leuchten für DIALux und Relux* als IFC (`lighting_ifc`) | *Datei › Export*, `export` | IFC 2x3: die Gebäude mit einem Geschoss je Etage, ein Raum (Space) je Raum mit der Beleuchtungsstärke, die er fordert, und die Leuchten in ihren Räumen mit ihrem Typ (Hersteller, Bestellnummer, Leistung, Lichtstrom) |

Beide Exporte des Berichts nehmen die Räume, die Leuchten haben oder Licht fordern;
die Option `room` gibt das Blatt eines Raums.

Die beiden Dateien für DIALux und Relux bringen alle Räume und ihre Leuchten in ein
anderes Lichtplanungsprogramm, damit dort keines von beiden ein zweites Mal
gezeichnet wird; `lighting_stf` nimmt die Option `room` ebenfalls. Sie nennen keine
Lichtverteilung: das andere Programm findet die Leuchte über Hersteller und
Bestellnummer, oder ihre LDT- oder IES-Datei wird dort zugewiesen. STF hat keine
öffentliche Beschreibung; die Datei enthält, was offene Exporter des Formats
schreiben. Die IFC-Datei wurde mit dem IFC-Leser von FreeCAD zurückgelesen. Keine
der beiden Dateien wurde bisher in DIALux evo oder ReluxDesktop geöffnet.

Der Bericht listet die Bereiche der Sehaufgabe eines Raums unter ihm. Das Blatt eines
Raums führt sie mit dem, was sie fordern, was sie bekommen, dem Mittel des Streifens um
sie und ob sie es erreichen.

Der Bericht hat die Blendungsbewertung jedes Raums in der Spalte *UGR*; ein Raum über
seinem Grenzwert erreicht nicht, was er fordert. Das Blatt eines Raums nennt die
Bewertung und ihren Grenzwert, zeigt die Beobachter mit ihrer und sagt, wenn der Raum
an angenommenen Sitzplätzen bewertet ist oder warum er nicht bewertet ist.

Der Bericht listet die Rettungswege, die Antipanikbereiche und die Arbeitsplätze mit
besonderer Gefährdung unter den Räumen, jeden mit dem, was er fordert, der
Beleuchtungsstärke an seinem dunkelsten Punkt und ob er es erreicht. Das Blatt eines
Raums, der ein Antipanikbereich ist oder einen Arbeitsplatz mit besonderer Gefährdung
hat, sagt in seinen Hinweisen, was er im Notbetrieb behält.

Der Bericht listet den Tageslichtquotienten der Räume, die einen fordern, unter der
Notbeleuchtung: im Mittel, am dunkelsten Punkt und auf der Hälfte der Nutzebene, und
ob der Raum ihn erreicht. Das Blatt eines solchen Raums sagt es in seinen Hinweisen.

## Prüfung

Die Prüfung *Beleuchtung: Räume und Leuchten* der Projektprüfung nennt, sobald ein Raum
für die Berechnung eingerichtet ist: eine Nutzung, die nicht in der Tabelle steht, eine
Nutzebene, die nicht unter der Decke liegt, Leuchten außerhalb des Grundrisses ihres
Raums, Leuchten, die nur aus ihrem Lichtstrom berechnet werden, und Leuchten, die
dunkel bleiben.

Die Prüfung nennt auch Möbel und Bereiche der Sehaufgabe, deren Mitte außerhalb des
Grundrisses ihres Raums liegt.

Die Prüfung nennt auch Beobachter, die außerhalb des Grundrisses ihres Raums stehen.

Die Prüfung *Notbeleuchtung: Rettungswege, Antipanikbereiche und Arbeitsplätze mit
besonderer Gefährdung* nennt einen Rettungsweg, der auf seiner Mittellinie oder seinem
Mittelstreifen zu dunkel oder zu ungleichmäßig ist, einen Weg, der außerhalb der Räume
seiner Etage verläuft, einen Ausgang, einen Knick oder eine Tür ohne Notleuchte
innerhalb von 2 m, einen Antipanikbereich, der zu dunkel oder zu ungleichmäßig ist, und
einen Arbeitsplatz mit besonderer Gefährdung, der sein Licht nicht behält.

Die Prüfung *Tageslicht: Räume, die einen Tageslichtquotienten fordern* nennt einen
Raum mit einem unter seinen Eingaben eingetragenen Tageslichtquotienten, der kein
Fenster zum Himmel hat oder ihn auf der Hälfte seiner Nutzebene nicht erreicht. Was
allein eine Nutzung fordert, gibt keine Warnung: der Bericht sagt, ob es erreicht ist.

## Befehlszeile

Alles, was der Arbeitsbereich tut, ist ein Befehl der
[Befehlszeile](../command-line.md) und des MCP-Servers:

```bash
openecraft-cli new_project --example office_lighting --path office.oec
openecraft-cli list_lighting_uses -p office.oec
openecraft-cli set_room_lighting -p office.oec --room +MR1 --use meeting --plane 750
openecraft-cli import_photometry -p office.oec --path panel.ldt --part PRJ.PANEL-LED-600
openecraft-cli estimate_luminaires -p office.oec --room +MR1 --part PRJ.PANEL-LED-600
openecraft-cli arrange_luminaires -p office.oec --room +MR1 --part PRJ.PANEL-LED-600
openecraft-cli add_furniture -p office.oec --room +MR1 --kind shelf --x 4700 --z 2000 --angle 90
openecraft-cli add_task_area -p office.oec --room +MR1 --x 1000 --z 1000 --use office
openecraft-cli add_observer -p office.oec --room +MR1 --x 1000 --z 2000 --angle 0
openecraft-cli add_escape_route -p office.oec --room +MR1 --points "2500,2000 1500,0"
openecraft-cli calculate_emergency_lighting -p office.oec
openecraft-cli set_glazing -p office.oec --id 57 --transmittance 0.8 --frame 0.2
openecraft-cli set_blind -p office.oec --id 57 --preset venetian_25 --lowered 0.5
openecraft-cli calculate_daylight -p office.oec --room +MR1
openecraft-cli set_daylight -p office.oec --outside 8000 --median 13900
openecraft-cli calculate_with_daylight -p office.oec --room +MR1
openecraft-cli set_daylight -p office.oec --month 6 --day 21 --time 14.5 --sky clear
openecraft-cli sun_position -p office.oec
openecraft-cli calculate_daylight_at_moment -p office.oec --room +MR1
openecraft-cli import_weather -p office.oec --path berlin.epw
openecraft-cli set_weather -p office.oec --synthetic
openecraft-cli calculate_daylight_year -p office.oec --room +MR1
openecraft-cli calculate_lighting -p office.oec --room +MR1
openecraft-cli report -p office.oec --kind lighting --format csv
openecraft-cli export -p office.oec --format lighting_report_pdf --path lighting.pdf
openecraft-cli export -p office.oec --format lighting_report --options room=+MR1 --path meeting.svg
openecraft-cli export -p office.oec --format lighting_stf --path office.stf
openecraft-cli export -p office.oec --format lighting_ifc --path office.ifc
```

`list_lighting` listet die Räume mit ihren Eingaben und Leuchten, `set_luminaire`
verschiebt, hängt ab oder dreht eine Leuchte, und `calculate_lighting` mit `--points`
gibt auch den Wert an jedem Punkt des Rasters.

`add_furniture`, `set_furniture` und `delete_furniture` stellen Möbel in einen Raum,
ändern sie und nehmen sie heraus, `add_task_area`, `set_task_area` und
`delete_task_area` tun dasselbe für Bereiche der Sehaufgabe, und `calculate_lighting`
liefert die Werte jedes Bereichs der Sehaufgabe.

`add_observer`, `set_observer` und `delete_observer` setzen Beobachter in einen Raum,
ändern sie und nehmen sie heraus, `set_room_lighting` mit `--ugr_limit` setzt den
Grenzwert des Raums, und `calculate_lighting` liefert die Blendungsbewertung des Raums
mit ihrem Grenzwert, seinem schlechtesten Sitzplatz und jedem Beobachter.

`add_escape_route`, `set_escape_route` und `delete_escape_route` fügen der Etage eines
Raums einen Rettungsweg hinzu, ändern ihn und nehmen ihn weg; `set_room_lighting` mit
`--open_area`, `add_task_area` und `set_task_area` mit `--high_risk` und
`set_luminaire` mit `--emergency`, dem Lichtstrom eines Notlichtbausteins, sagen, was
gefordert ist und was leuchtet; `calculate_emergency_lighting` liefert die Wege und die
Räume mit ihrem Licht im Notbetrieb.

`calculate_daylight` liefert den Tageslichtquotienten eines Raums oder aller Räume mit
seinen Fenstern, mit `--points` an jedem Punkt des Rasters; `set_glazing` legt das
Glas und den Rahmen eines Fensters über die Id fest, die `list_lighting` zeigt, und
`set_room_lighting` mit `--daylight_factor`, `--glass_dirt` und `--wall_thickness`, was
der Raum fordert, die Verschmutzung seines Glases und wie dick seine Außenwände sind.
`set_daylight` legt die Beleuchtungsstärke im Freien und den Median der
Beleuchtungsstärke im Freien des Grundstücks fest, und `calculate_with_daylight`
liefert die Räume mit ihren Leuchten und dem Tageslicht zusammen, mit `--outside` bei
einer anderen Beleuchtungsstärke im Freien.

`set_daylight` legt mit `--month`, `--day`, `--time`, `--sky` und `--zone` (oder
`--zone_of_longitude`) den Zeitpunkt des Grundstücks fest. `sun_position` sagt, wo die
Sonne dann steht – oder an einem angegebenen Ort, Datum und einer Uhrzeit –, mit
Sonnenaufgang und Sonnenuntergang, und `calculate_daylight_at_moment` liefert die
Räume in Lux unter der Sonne und dem Himmel des Zeitpunkts, mit ihren Sonnenflecken,
den Sonnenstunden dieses Tags und der Blendung durch die Fenster (`glare`: die
Tageslicht-Blendungswahrscheinlichkeit und ihre Klasse am ungünstigsten Sitzplatz und
an jedem Beobachter).

`set_blind` gibt einem Fenster – mit `--id` – oder jedem Fenster eines Raums zum
Himmel – mit `--room` – einen Sonnenschutz: einen üblichen mit `--preset` (`screen`,
`roller_blind`, `blackout`, `venetian_25`, `louvres_80`) oder einen aus
`--kind fabric` mit `--transmittance` und `--openness` oder aus `--kind slats` mit
`--width`, `--spacing`, `--angle` und `--reflectance`; `--lowered` sagt, wie weit er
unten ist, 0 bis 1, und `--remove` entfernt ihn. `list_lighting` zeigt den
Sonnenschutz jedes Fensters.

`import_weather` liest eine Wetterdatei (EPW) als Wetterjahr des Grundstücks;
`set_weather` nimmt ihren Text (`--content`, `--file`), stellt mit `--synthetic` ein Jahr
zusammen – bei `--latitude` und `--longitude` oder am Ort des Grundstücks – oder
entfernt das Jahr mit `--remove`. `calculate_daylight_year` liefert die
Tageslichtautonomie, die Anteile der zu dunklen, nutzbaren und zu hellen Stunden, die
Sonnenstunden, die Stunden mit heruntergelassenem Sonnenschutz, das Mittel jedes
Monats und den Anteil der Stunden mit Blendung durch die Fenster (`glare`) eines Raums
oder jedes Raums, mit `--points` an jedem Punkt des Rasters;
`set_room_lighting` mit `--blinds_fixed` lässt den Sonnenschutz eines Raums das ganze
Jahr wie eingestellt.

## Das Beispiel

Das Beispielprojekt *19 · Bürobeleuchtung* (`office_lighting`) hat ein Großraumbüro,
einen Korridor und einen Besprechungsraum auf einer Etage: LED-Panels mit eigener
Lichtverteilung in den Büros, Downlights im Korridor, jeder Raum mit dem Feld, das
*Anordnen* ihm gibt, der Installationsplan der Etage und der Bericht der Räume als
Seiten.

Das Büro ist mit zwei Blöcken von Schreibtischen und einem Regal möbliert, der
Besprechungsraum mit seinem Tisch; jeder Schreibtisch und der Tisch ist ein Bereich der
Sehaufgabe, der erreicht, was sein Raum fordert.

An jedem Schreibtisch des Büros sitzt ein Beobachter, der über ihn hinweg blickt. Die
Panels haben eine Prismenabdeckung gegen Blendung: die Bewertung bleibt unter UGR 19,
an den Beobachtern des Büros und an den angenommenen Sitzplätzen des
Besprechungsraums.

Fällt das Netz aus, halten Notlichtbausteine jedes zweite Panel des Büros mit 300 lm und
die Downlights des Korridors mit 150 lm am Leuchten. Das Büro ist ein Antipanikbereich,
und ein Rettungsweg führt aus ihm durch seine Tür und den Korridor entlang zum Eingang;
beide erreichen das Geforderte.

Bei Tag geben die Fenster des Büros – ein Band in einer Wand und ein Fenster in der
Wand daneben – und des Besprechungsraums der Hälfte ihrer Nutzebenen mehr als die
2,2 %, die 300 lx bei den 13 900 lx sind, die als Median der Beleuchtungsstärke im
Freien des Grundstücks eingetragen sind.

Das Gebäude steht in Berlin, die Fenster des Büros nach Süden. Der Zeitpunkt des
Grundstücks ist der 21. März um 10:00 unter klarem Himmel: Die Sonne scheint ins Büro
und zeichnet ihre Flecken auf den Boden, und nicht in den Besprechungsraum auf der
Nordseite. Die drei Fenster nach Süden haben Jalousien, halb heruntergelassen: Die
Flecken kommen allein aus den unteren Hälften der Fenster, und die Lamellen schicken
einen Teil der Sonne an die Decke.

Das Grundstück hat ein Jahr aus typischen Tagen an seinem Ort. Über dieses Jahr gibt
das Tageslicht allein dem Büro die geforderten 500 lx in etwa 60 % seiner
Nutzungsstunden, mit dem Sonnenschutz unten in den Stunden, in denen die Sonne auf die
Tische scheint; der Besprechungsraum auf der Nordseite erreicht sie in etwa 40 %, und
die Sonne kommt kaum hinein.

Zum Zeitpunkt des Grundstücks bleibt die Blendung durch die Fenster an den Tischen des
Büros nicht wahrnehmbar, der Sonnenschutz halb unten. Über das Jahr stört sie am
ungünstigsten Tisch in etwa 4 % der Nutzungsstunden, der Sonnenschutz unten in den
Sonnenstunden; im Besprechungsraum, der keinen hat, stört sie am angenommenen Sitzplatz
nächst dem Fenster, der zu ihm blickt, in etwa 16 %.
