# Calcul d'éclairage

Calculer la lumière des luminaires dans les salles d'un plan : l'éclairement sur le plan utile sous forme de carte, le champ de luminaires dont une salle a besoin, et un rapport de ce que chaque salle demande et atteint.

## Ce qui est calculé

Le calcul prend les salles telles que l'[implantation](panel-layout.md) les a : leurs
plans, leurs hauteurs et leurs murs intérieurs, et les luminaires qui y sont placés.
Rien n'est dessiné une seconde fois.

- **Luminaires** : les éléments d'une salle dont l'article est un luminaire de
  l'installation du bâtiment. Celui du plafond peut être suspendu sous lui et tourné ;
  sa lumière est la distribution lumineuse de son article
  ([distributions lumineuses](#distributions-lumineuses)).
- **Plan utile** : l'éclairement est calculé aux points d'une grille sur le plan utile
  de la salle, sans une bande le long des murs. La distance des points suit la taille
  de la salle (0,2 m dans une salle de 1 m, 1 m dans une salle de 10 m).
- **Lumière directe** : la lumière de chaque luminaire atteint chaque point selon la
  loi de l'inverse du carré, avec l'intensité que sa distribution lumineuse a dans
  cette direction ; les murs lui font de l'ombre.
- **Lumière réfléchie** : plafond, murs et sol sont divisés en éléments de surface qui
  renvoient la lumière qu'ils reçoivent, selon leur facteur de réflexion, jusqu'à ce
  qu'il ne reste rien à renvoyer. Un mur intérieur garde la lumière de son côté.
- **Mobilier** : bureaux, étagères, séparations et machines sont des parallélépipèdes
  qui font de l'ombre et réfléchissent la lumière ; les armoires qui se trouvent dans
  une salle sont de tels parallélépipèdes sans être dessinées une seconde fois. Un
  point du plan utile situé dans un parallélépipède qui le traverse ne fait pas partie
  du plan ([mobilier et zones de travail](#mobilier-et-zones-de-travail)).
- **Zones de travail** : des rectangles à une hauteur où la lumière est calculée en
  des points propres et doit atteindre ce qui s'y fait.
- **Éblouissement** : le taux d'éblouissement unifié (UGR) des luminaires, aux yeux
  des observateurs d'une salle ou à des places supposées
  ([éblouissement](#éblouissement)).
- **Lumière du jour** : une scène à part, le facteur de lumière du jour : ce qu'un ciel
  couvert donne au plan utile à travers les fenêtres, les luminaires éteints ; et les
  salles avec leurs luminaires et la lumière du jour ensemble.
- **Soleil et ciel à un moment** : la lumière du jour en lux un jour donné, à une
  heure et sous un ciel dégagé, partiellement nuageux ou couvert, avec le soleil là où
  le lieu du terrain le place et les taches de soleil qu'il projette.
- **Stores** : une fenêtre a un store en toile ou à lames, descendu autant qu'il l'est ;
  à un moment, il retire le soleil et le ciel à la partie qu'il couvre et diffuse dans
  la salle ce qu'il laisse passer.
- **Une année météorologique** : la lumière du jour d'une salle à chaque heure d'une
  année en son lieu : l'autonomie en lumière du jour, les heures trop sombres et trop
  claires et les heures de soleil.
- **Résultat** : l'éclairement à maintenir en moyenne, au point le plus sombre et au
  point le plus clair, l'uniformité (point le plus sombre sur la moyenne), l'éclairement
  des murs et du plafond, le flux lumineux, la puissance et la puissance par surface.

Le résultat est une aide à la planification, pas une vérification selon une norme :
l'éclairement à maintenir de la salle avec son mobilier, sans lumière du jour.

## Distributions lumineuses

Un article prend la distribution lumineuse que son fabricant publie, sous forme de
fichier EULUMDAT (`.ldt`) ou IES (`.ies`), dans l'onglet *Graphiques* de
l'[éditeur d'articles](parts.md), qui l'affiche en diagramme polaire avec son flux
lumineux. Elle est enregistrée avec l'article, dans le projet et sur le serveur
d'articles. Les luminaires génériques du catalogue en ont une.

| L'article a | Le calcul utilise |
| --- | --- |
| Une distribution lumineuse | Les intensités du fichier, tournées avec le luminaire |
| Seulement un flux lumineux (`Luminous flux: 3600 lm` dans ses données techniques) | Une surface mate qui éclaire vers le bas avec ce flux ; les résultats la nomment comme estimée |
| Ni l'un ni l'autre | Rien : le luminaire reste sombre, et le contrôle le nomme |

## Les entrées d'une salle

| Entrée | Signification | Valeur par défaut |
| --- | --- | --- |
| *Usage* | À quoi sert la salle : bureau, salle de réunion, couloir, atelier, salon et d'autres, chacun avec l'éclairement et l'uniformité qu'il demande (`list_lighting_uses`) | Aucun |
| *Éclairement requis*, *Uniformité requise* | Les valeurs saisies passent avant celles de l'usage | Celles de l'usage |
| *Plan utile* | Hauteur au-dessus du sol | 750 mm |
| *Zone de bord* | Bande le long des murs qui ne fait pas partie du plan utile | 500 mm |
| Facteurs de réflexion | Du plafond, des murs et du sol | 0,7, 0,5, 0,2 |
| *Facteur de maintenance* | La part de la lumière qui reste avec des lampes vieillies et des surfaces sales | 0,8 |
| *Limite de l'indice d'éblouissement* | Indice d'éblouissement (UGR) maximal admis, 10 à 40 | Celle de l'usage |

Les valeurs des usages sont celles couramment publiées d'après EN 12464-1 pour les
lieux de travail (un bureau 500 lx avec une uniformité de 0,6, un couloir 100 lx avec
0,4) et des valeurs indicatives usuelles pour les logements.

Les usages des lieux de travail nomment aussi l'indice d'éblouissement maximal admis
(un bureau UGR 19, un couloir UGR 28).

## Mobilier et zones de travail

*Éclairage › Mobilier* place un meuble dans la salle choisie ; *Données d'éclairage*
propose la même chose sous *Mobilier et zones de travail*.

| Type | Largeur × profondeur × hauteur | Facteur de réflexion |
| --- | --- | --- |
| *Bureau* (`desk`) | 1600 × 800 × 750 mm | 0,5 |
| *Étagère* (`shelf`) | 1000 × 400 × 2000 mm | 0,5 |
| *Séparation* (`partition`) | 1600 × 60 × 1600 mm | 0,5 |
| *Machine* (`machine`) | 2000 × 1000 × 1800 mm | 0,3 |

Un meuble est un parallélépipède. Son nom, son emplacement, sa rotation, sa taille, sa
hauteur au-dessus du sol (une étagère murale) et son facteur de réflexion se règlent
dans *Données d'éclairage*, et il se fait glisser à sa place dans la vue d'éclairage.
Il fait de l'ombre à la lumière des luminaires et à celle que les surfaces
réfléchissent, et ses faces réfléchissent elles-mêmes la lumière.

*Éclairage › Zone de travail* ajoute une zone de travail : un rectangle où la lumière
est calculée en des points propres. Si un meuble est choisi, elle repose sur son dessus
et se déplace, tourne et monte avec lui. Une zone de travail doit atteindre
l'éclairement et l'uniformité de son usage, ou des valeurs saisies, ou ceux de sa
salle. La bande de 500 mm autour d'elle doit atteindre le palier inférieur, avec une
uniformité de 0,4.

| Zone de travail | Bande autour |
| --- | --- |
| 750 lx et plus | 500 lx |
| 500 lx | 300 lx |
| 300 lx | 200 lx |
| 200 lx | 150 lx |
| Moins | La même valeur |

Un clic sur ce qui est choisi choisit ce qui se trouve dessous : le bureau sous sa zone
de travail. *Supprimer* retire de sa salle le meuble ou la zone de travail choisis.

## Éblouissement

L'éblouissement des luminaires est évalué par le taux d'éblouissement unifié (UGR,
CIE 117) : la luminance de chaque luminaire tel qu'un observateur le voit, sa taille
dans le champ de vision et son écart par rapport à la ligne de visée (indice de
position de Guth), face à la luminance du fond que la lumière réfléchie de la salle
donne aux yeux.

*Éclairage › Observateur* place un observateur dans la salle choisie : un emplacement,
la hauteur des yeux (1200 mm assis, 1700 mm debout) et la direction du regard, réglés
dans *Données d'éclairage* et glissés dans la vue d'éclairage, qui écrit l'indice sous
chaque observateur. Une salle sans observateurs est évaluée à des places supposées :
sur une grille de 1,5 m, assis, regardant le long des deux axes de la salle.
*Éclairage › Éblouissement* les affiche, chacune regardant dans la direction où les
luminaires éblouissent le plus. L'indice d'une salle est celui de sa plus mauvaise
place ; il doit respecter la limite de l'usage, ou la *Limite de l'indice
d'éblouissement* saisie pour la salle.

| Quoi | Comment cela compte |
| --- | --- |
| Luminance d'un luminaire | Son intensité vers les yeux divisée par la surface lumineuse vue de là, à l'état neuf : sans le facteur de maintenance |
| Un luminaire long ou proche | Partie par partie |
| Un luminaire derrière du mobilier ou un mur | Pas du tout |
| Champ de vision | Les luminaires devant et au-dessus des yeux, aussi loin sur le côté et vers le haut que va l'indice de position |
| Fond | La lumière que les surfaces réfléchissent vers les yeux, dans la direction du regard |

| Une salle n'est pas évaluée quand | Pourquoi |
| --- | --- |
| Un luminaire n'a pas de distribution lumineuse ou pas de surface lumineuse : calculé d'après son flux lumineux, resté sombre, ou sur un mur | Sa luminance n'est pas connue |
| Une surface lumineuse est inférieure à 0,005 m² ou supérieure à 1,5 m² | L'indice n'est pas prévu pour de telles sources |
| Un luminaire envoie moins d'un dixième de sa lumière vers le bas | La lumière par le plafond n'est pas évaluée ainsi |
| Aucune lumière n'est réfléchie vers les yeux | Il n'y a pas de fond auquel comparer les luminaires |

L'indice est une aide à la planification comme l'éclairement : calculé pour les
emplacements et les directions donnés, non tiré du tableau d'un fabricant.

## Éclairage de secours

Quand le secteur tombe, seuls les luminaires allumés en fonctionnement de secours
éclairent les salles. Le calcul prend ce qu'ils donnent directement sur le sol, 20 mm
au-dessus et sans la lumière que les surfaces réfléchissent, et le compare à ce qui est
demandé :

| Où | Demandé | Calculé en |
| --- | --- | --- |
| Chemin d'évacuation | 1 lx sur son axe et 0.5 lx sur sa bande centrale, moitié moins large que le chemin ; le point le plus clair au plus 40 fois le plus sombre | Des points tous les 250 mm le long du chemin, salle par salle |
| Zone antipanique | 0.5 lx sur le sol moins une bordure de 500 mm ; le point le plus clair au plus 40 fois le plus sombre | Les points de la salle |
| Zone de travail à haut risque | Un dixième de l'éclairement de son usage, au moins 15 lx, avec une uniformité de 0.1 | Les points de la zone de travail |

Les valeurs sont celles couramment publiées. Le résultat est une aide à la
planification, pas une vérification selon une norme.

| Un luminaire est allumé en fonctionnement de secours quand | Avec |
| --- | --- |
| Son article a `Emergency luminous flux: 250 lm` ou `Emergency luminous flux: 10 %` dans ses données techniques | Ce flux lumineux, ou cette part du sien |
| Il a un *Module de secours* dans *Données d'éclairage* | Le flux lumineux saisi là, quoi que dise son article |

Un bloc de secours, un luminaire dont le symbole de plan est le bloc de secours, est
éteint tant que le secteur est présent et ne compte pas dans le calcul habituel. Un
luminaire avec un module de secours compte dans les deux.

*Éclairage › Chemin d'évacuation* ajoute un chemin au niveau de la salle choisie, du
centre de la salle à sa porte. Choisi dans la vue d'éclairage, il montre ses points :
on les fait glisser, un double clic sur le chemin en ajoute un, et *Données
d'éclairage* a son nom, sa largeur (de 500 à 2000 mm) et ses points. Un chemin mène à
travers salles et portes jusqu'à sa sortie, son dernier point. Un bloc de secours doit
se trouver à moins de 2 m de la sortie, de chaque coude et de chaque porte que le
chemin franchit ; la vue marque les endroits qui n'en ont pas et le point le plus
sombre d'un chemin qui n'atteint pas ce qui est demandé.

*Zone antipanique* parmi les entrées d'une salle et *Zone de travail à haut risque*
dans le formulaire d'une zone de travail demandent leurs valeurs.
*Éclairage › Secours* affiche les salles en fonctionnement de secours, sur une échelle
propre de 0.2 à 100 lx.

## Lumière du jour

De jour, les salles reçoivent leur lumière par leurs fenêtres. La scène *Facteur de
lumière du jour* calcule ce qu'un ciel couvert donne au plan utile, les luminaires
éteints, en pourcentage de la lumière en terrain dégagé sous le même ciel : le facteur
de lumière du jour. Il ne dépend ni du lieu, ni de l'heure, ni de l'orientation des
fenêtres.

- La lumière du jour entre par les fenêtres des murs extérieurs d'une salle et par les
  fenêtres de toit au-dessus d'elle. Une fenêtre dans un mur vers une autre salle du
  même niveau n'en laisse pas entrer.
- Un point reçoit la lumière de la partie du ciel qu'il voit à travers chaque fenêtre,
  la lumière que le sol extérieur renvoie (il réfléchit 0,2 de ce qu'il reçoit) et la
  lumière que réfléchissent le plafond, les murs, le sol et le mobilier. Le mobilier
  fait de l'ombre aux fenêtres.
- Le vitrage réfléchit moins que le mur où il se trouve, de jour comme sous les
  luminaires.
- L'ouverture d'une fenêtre est aussi profonde que les murs extérieurs de sa salle
  sont épais, 300 mm sans valeur (*Murs extérieurs* parmi les entrées de la salle) ;
  une fenêtre de toit est aussi profonde que son toit est épais. Une ouverture profonde
  cache une partie du ciel aux points situés à côté d'elle.
- Les bâtiments du terrain entourent la salle : les murs extérieurs et les dessus des
  autres salles et les toits avec leurs débords, ceux de son propre bâtiment aussi. Ils
  cachent le ciel et renvoient 0,3 de la lumière qu'ils reçoivent, et le sol à leur
  pied est plus sombre.

| Une fenêtre laisse passer | D'où |
| --- | --- |
| La transmission lumineuse de son vitrage, 0,7 sans valeur | *Données d'éclairage* de sa salle, ou `Light transmittance: 80 %` dans les données techniques de son article |
| Moins la part de son cadre et de ses croisillons, 0,3 sans valeur | *Données d'éclairage*, ou `Frame share: 20 %` dans les données techniques de son article |
| Moins la salissure du vitrage, 0,9 sans valeur | *Salissure du vitrage* parmi les entrées de la salle |

Une salle demande le facteur de lumière du jour de son usage – 2 % là où l'on
travaille, 1,5 % dans un séjour, 1 % dans une chambre, aucun dans les couloirs et les
réserves – ou celui saisi comme *Facteur de lumière du jour* parmi ses entrées. Elle
l'a quand la moitié du plan utile l'atteint : c'est la médiane qui compte, pas la
moyenne, qu'une bande claire près des fenêtres relève.

Le terrain peut dire ce que le ciel donne sur son lieu : la *Médiane de l'éclairement
extérieur*, l'éclairement sous le ciel dégagé qu'atteint la moitié des heures de jour
d'une année, d'après les données climatiques du lieu. Une salle dont l'usage demande
de la lumière du jour demande alors le facteur de lumière du jour qui y donne 300 lx
– 2,2 % pour 13 900 lx – et un facteur de lumière du jour saisi pour la salle reste.

Les arbres, les bâtiments hors du terrain et le relief autour de lui ne font pas
partie du calcul. Les valeurs demandées sont celles couramment publiées. Le résultat
est une aide à la planification, pas une vérification selon une norme.

*Éclairage › Facteur de lumière du jour* affiche les salles de jour, sur une échelle
propre de 0.2 à 20 %.

*Éclairage › Avec lumière du jour* affiche les salles avec leurs luminaires et la
lumière du jour ensemble : l'éclairement des luminaires et, en chaque point, son
facteur de lumière du jour de l'*Éclairement extérieur* du terrain, 10 000 lx sous un
ciel couvert sans valeur. Le taux d'éblouissement et les zones de travail restent ceux
des luminaires seuls et ne sont pas affichés dans cette scène.

*Éclairage › À un moment* affiche les salles de jour à un moment : un jour de l'année,
une heure et un ciel, en lux sur une échelle à part jusqu'à 50 000 lx. Le soleil se
trouve là où le lieu et le moment le placent – la latitude, la longitude et le nord du
point de référence du terrain (*Point de référence*) – et entre par les fenêtres comme
un faisceau : les taches de soleil sur le sol et les murs sont entourées sur le plan
et en 3D, et les côtés des ouvertures, les bâtiments et les toits du terrain leur font
de l'ombre.

- *Éclairage › Moment* définit le mois, le jour, l'heure – un curseur à travers la
  journée – et le ciel, et indique à quelle hauteur se trouve le soleil, dans quelle
  direction, et quand il se lève et se couche. Les horloges suivent le fuseau horaire
  de la longitude ; avec *Saisi*, leur avance sur l'UTC est saisie, heure d'été
  comprise.
- Le ciel est dégagé, partiellement nuageux ou couvert : les ciels généraux normalisés
  CIE 12 et 7 et le ciel couvert normalisé, aussi lumineux que la disponibilité de
  lumière du jour de l'IES les donne pour la hauteur du soleil. Un ciel dégagé est le
  plus lumineux autour du soleil.
- Le verre laisse passer d'autant moins de lumière qu'elle arrive à plat ; le sol et
  les faces extérieures renvoient ce que le soleil et le ciel leur donnent.
- *Données d'éclairage* indique pour la salle choisie ce qu'elle a à ce moment et
  pendant combien d'heures de ce jour le soleil y entre ; la feuille de la salle dans
  le rapport en porte une note dès que le moment a été défini.

Sans latitude ni longitude, le soleil ne peut pas être situé : la scène reste vide, et
le contrôle *Lumière du jour* le signale dès que le moment a été défini. Les taches
sont entourées telles que les fenêtres les projettent : le mobilier de la salle ne les
coupe pas. La brume d'un lieu, les nuages qui passent et la météo d'une année ne font
pas partie d'un moment.

Une fenêtre donnant sur le ciel peut avoir un **store** : *Données d'éclairage* liste
sous *Stores* les fenêtres de la salle choisie, chacune avec un store courant à
choisir – une toile screen, un store enrouleur translucide, un store occultant, un
store vénitien à lames de 25 mm, un brise-soleil orientable à lames de 80 mm – et ses
valeurs, et *Éclairage › Stores* en donne un à toutes les fenêtres de la salle, les
descend entièrement ou à moitié, les relève ou les enlève.

- Un store est descendu depuis le bord supérieur de sa fenêtre d'une part de sa
  hauteur ; la partie en dessous reste ouverte.
- Une *toile* laisse passer une part de la lumière (*Facteur de transmission*) ; la
  part faite d'*Ouvertures* continue tout droit, et le soleil avec elle, le reste est
  diffusé, moitié vers le haut et moitié vers le bas.
- Des *lames* ont une largeur, un écartement, une *Inclinaison* – 0° à plat, 90°
  fermées avec le bord extérieur en bas – et un *Facteur de réflexion*. La lumière qui
  passe entre deux lames continue tout droit : des lames à plat de 25 mm espacées de
  20 mm laissent passer le soleil en dessous de 39° et plus du tout au-dessus. Ce
  qu'une lame arrête, elle le réfléchit, vers la lame du dessus ou du dessous et de là
  dans la salle : le soleil venu d'en haut monte au plafond.
- Les taches de soleil s'arrêtent là où commence un store qui ne laisse passer aucun
  soleil, et les stores descendus sont dessinés le long de leurs fenêtres sur le plan
  et devant elles en 3D.

Les stores appartiennent à la lumière du jour à un moment et sur une année : le
facteur de lumière du jour, les salles avec leurs luminaires et la lumière du jour
ensemble et les heures de soleil sont ceux des fenêtres sans eux. Un store est
considéré comme situé dans la face intérieure de sa fenêtre, de quelque côté du
vitrage qu'il soit, et les lames bombées ou perforées ne sont pas distinguées des
lames plates.

L'**éblouissement par les fenêtres** est évalué au moment du terrain et sur l'année, aux
observateurs d'une salle ou, sans eux, à ses places supposées – celles-ci regardent le
long des deux axes de la salle, dans les deux sens – et la direction de vue la plus
défavorable compte. La mesure est la probabilité d'éblouissement par la lumière du jour
(DGP) de Wienold et Christoffersen : la part des personnes que la vue gêne, à partir
de l'éclairement aux yeux et de la luminance, de la taille et de la place dans le
champ visuel de chaque source d'éblouissement – les morceaux des fenêtres avec le
ciel, le sol et ce qui se trouve dehors derrière eux, un store qui les couvre, et le
soleil là où il est vu.

- *Données d'éclairage* donne la probabilité à la place la plus défavorable de la salle
  au moment, et celle d'un observateur, avec la façon dont elle est ressentie :
  *imperceptible* jusqu'à 0,35, *perceptible* jusqu'à 0,40, *gênant* jusqu'à 0,45,
  *intolérable* au-delà. La vue d'éclairage l'écrit sous chaque observateur, et la
  feuille de la salle dans le rapport en porte une note.
- Sur l'année compte, à chaque place, la part des heures d'utilisation avec un
  éblouissement gênant – une probabilité au-dessus de 0,40. La probabilité d'une heure
  vient de l'éclairement aux yeux seul (la forme simplifiée des mêmes auteurs) ou, là où
  le soleil est vu, avec le soleil comme source d'éblouissement.
- Un store descendu la réduit : aucun soleil n'est vu à travers un tissu sans
  ouvertures, et moins de lumière atteint les yeux.

Comme pour les luminaires, les fenêtres sont neuves, sans la saleté sur le vitrage ;
les surfaces de la salle comptent dans la lumière aux yeux mais ne sont pas des
sources d'éblouissement.

Une **année météorologique** dit ce que la lumière du jour donne à une salle sur
toutes ses heures d'utilisation. *Éclairage › Météo* et le volet *Lumière du jour sur
l'année* lisent un fichier météo (EPW) du lieu – le rayonnement du soleil et du ciel
pour chacune des 8760 heures d'une année – ou, avec *Jours typiques*, composent pour
le lieu du terrain une année de jours dégagés, partiellement nuageux et couverts :
assez pour comparer des salles et des fenêtres quand aucun fichier n'est disponible,
pas la météo du lieu. L'éclairement qu'atteint la moitié des heures de jour de l'année
devient la *Médiane de l'éclairement extérieur* du terrain.

- Le ciel de chaque heure suit le soleil et les nuages de cette heure (le ciel tout
  temps de Perez). La salle est calculée une fois pour chacune des 145 zones du ciel,
  et chaque heure est composée à partir d'elles, avec le soleil là où il se trouve.
- L'*Autonomie en lumière du jour* est la part des heures d'utilisation où la lumière
  du jour seule atteint l'éclairement requis : en chaque point du plan utile sous
  forme de carte (*Éclairage › Autonomie en lumière du jour*), en moyenne sur le plan,
  et la part du plan où elle vaut au moins la moitié des heures.
- Les heures d'utilisation suivent l'usage de la salle : un bureau de 8 h à 18 h cinq
  jours par semaine, une salle de classe de 8 h à 16 h, une surface de vente de 9 h à
  20 h six jours.
- *Trop sombre* et *Trop clair* sont les parts des heures d'utilisation avec moins de
  100 lx et avec plus de 3000 lx de lumière du jour sur le plan utile.
- *Éclairage › Heures de soleil* affiche les heures de l'année où le soleil éclaire
  chaque point du plan utile, stores relevés.
- Sur l'année, les stores d'une salle sont comme réglés aux heures où le soleil
  éclaire son plan utile, et relevés aux autres ; avec *Stores sur l'année › Comme
  réglés toute l'année* dans *Données d'éclairage*, ils restent comme réglés.
- Le volet *Lumière du jour sur l'année* liste les salles avec ces valeurs et affiche
  chaque heure de l'année de la salle choisie : les jours de gauche à droite, les
  heures de chacun de bas en haut, dans les couleurs de l'éclairement.
- *Éblouissement* dans ce volet et *Heures d'éblouissement par les fenêtres* dans
  *Données d'éclairage* donnent la part des heures d'utilisation avec un éblouissement
  gênant à la place où elle est la plus grande.

L'année d'une salle prend quelques secondes. Elle est calculée en arrière-plan – dans
le navigateur pas à pas, avec sa progression dans le volet et dans la barre d'état –
et reste jusqu'à ce que la salle de jour, ses stores, son usage ou la météo changent ;
les luminaires ne la changent pas. Le rapport n'a pas de lignes de l'année :
`calculate_daylight_year` en donne les valeurs.

## L'espace de travail Éclairage

*Outils › Éclairage* ouvre l'espace de travail *Éclairage* avec son onglet
([interface utilisateur](../user-interface.md)).

- La *Vue d'éclairage* affiche les salles d'un niveau avec leurs luminaires et
  l'éclairement en bandes de couleur, isolignes et valeurs ; *3D* affiche les salles
  avec l'éclairement de leurs plafonds, murs et sols. Un luminaire au plafond se fait
  glisser vers son nouvel emplacement et la carte suit.
- *Données d'éclairage* contient les entrées de la salle choisie, ou l'emplacement, la
  suspension et la rotation du luminaire choisi.
- *Résultats d'éclairage* liste les salles avec ce qui est requis et atteint.
- Le mobilier et les zones de travail sont dessinés sur le plan et en 3D, et se
  choisissent et se font glisser comme les luminaires ; une zone de travail affiche son
  éclairement moyen, et *Résultats d'éclairage* liste les zones de travail sous leurs
  salles.
- Les observateurs sont dessinés sur le plan avec la direction de leur regard et leur
  indice d'éblouissement, et en 3D à la hauteur de leurs yeux ; *Résultats d'éclairage*
  a l'indice de chaque salle dans la colonne *UGR* et liste les observateurs sous
  leurs salles.
- Les chemins d'évacuation sont posés sur les salles de leur niveau avec leur nom,
  l'éclairement à leur point le plus sombre et le plus grand sur le plus petit ;
  *Résultats d'éclairage* liste les chemins d'évacuation, les zones antipanique et les
  zones de travail à haut risque sous les salles.
- *Données d'éclairage* liste les fenêtres de la salle choisie avec leur vitrage et
  leur cadre ; *Résultats d'éclairage* liste le facteur de lumière du jour des salles
  qui en demandent un sous l'éclairage de secours. Sans rien de choisi, *Données
  d'éclairage* contient la lumière du jour du terrain : l'*Éclairement extérieur* et
  la *Médiane de l'éclairement extérieur*.
- *Lumière du jour sur l'année* contient l'année météorologique du terrain et liste
  les salles avec leur autonomie en lumière du jour, leurs heures trop sombres et trop
  claires et leurs heures de soleil ; le groupe *Année* de l'onglet affiche les deux
  cartes de l'année et ouvre le volet.

Les salles sont calculées en arrière-plan dès qu'elles changent.

## Un champ de luminaires

Avec une salle choisie, *Données d'éclairage* propose les luminaires de plafond sous
*Champ de luminaires*. *Disposer* place au plafond le plus petit champ régulier du
luminaire choisi qui atteint l'éclairement requis, en une seule étape d'annulation. Le
nombre est trouvé en calculant des champs de rangées et de colonnes, pas dans un
tableau. Les luminaires qui s'y trouvent laissent la place au champ, ou restent et
comptent avec *Conserver les luminaires au plafond*.

## Rapport et export

| Sortie | Où | Contenu |
| --- | --- | --- |
| Rapport *Éclairage des salles (éclairement)* (`lighting`) | Volet *Rapports*, une page de rapport, `report` | Une ligne par salle : usage, valeurs requises, éclairement moyen et minimal, uniformité, luminaires, flux lumineux, puissance, puissance par surface et si la salle atteint ce qu'elle demande |
| Export *Rapport d'éclairage* en PDF (`lighting_report_pdf`) | *Fichier › Export*, `export` | Une page par salle : le plan avec la carte, ses valeurs et sa légende, les résultats, les bases du calcul, les luminaires avec leurs articles, et la remarque qu'il s'agit d'une aide à la planification |
| Export *Rapport d'éclairage* en SVG (`lighting_report`) | *Fichier › Export*, `export` | Les mêmes feuilles l'une sous l'autre dans un seul dessin |
| Export *Salles et luminaires pour DIALux et Relux* en STF (`lighting_stf`) | *Fichier › Export*, `export` | Les salles avec leur contour, leur hauteur, leur plan utile, leurs portes et fenêtres et les luminaires à leur place, tournés comme ici ; une section par sorte de luminaire avec fabricant, référence de commande, dimensions, puissance et flux lumineux |
| Export *Salles et luminaires pour DIALux et Relux* en IFC (`lighting_ifc`) | *Fichier › Export*, `export` | IFC 2x3 : les bâtiments avec un étage par niveau, un espace par salle avec l'éclairement qu'elle demande, et les luminaires dans leurs salles avec leur type (fabricant, référence de commande, puissance, flux lumineux) |

Les deux exports du rapport prennent les salles qui ont des luminaires ou demandent
de la lumière ; l'option `room` donne la feuille d'une seule salle.

Les deux fichiers pour DIALux et Relux portent toutes les salles et leurs luminaires
dans un autre logiciel d'éclairage, pour que ni les unes ni les autres n'y soient
dessinés une seconde fois ; `lighting_stf` prend aussi l'option `room`. Ils ne nomment
aucune distribution lumineuse : l'autre logiciel trouve le luminaire par son
fabricant et sa référence de commande, ou son fichier LDT ou IES y est attribué. STF
n'a pas de description publique ; le fichier contient ce qu'écrivent des exporteurs
ouverts de ce format. Le fichier IFC a été relu avec le lecteur IFC de FreeCAD. Aucun
des deux fichiers n'a encore été ouvert dans DIALux evo ni dans ReluxDesktop.

Le rapport liste les zones de travail d'une salle sous celle-ci. La feuille d'une salle
les présente avec ce qu'elles demandent, ce qu'elles reçoivent, la moyenne de la bande
autour d'elles et si elles l'atteignent.

Le rapport a l'indice d'éblouissement de chaque salle dans la colonne *UGR* ; une salle
au-dessus de sa limite n'atteint pas ce qu'elle demande. La feuille d'une salle nomme
l'indice et sa limite, montre les observateurs avec le leur et dit quand la salle est
évaluée à des places supposées ou pourquoi elle n'est pas évaluée.

Le rapport liste les chemins d'évacuation, les zones antipanique et les zones de
travail à haut risque sous les salles, chacun avec ce qu'il demande, l'éclairement à
son point le plus sombre et s'il l'atteint. La feuille d'une salle qui est une zone
antipanique ou qui a une zone de travail à haut risque dit dans ses notes ce qu'elle
garde en fonctionnement de secours.

Le rapport liste le facteur de lumière du jour des salles qui en demandent un sous
l'éclairage de secours : en moyenne, au point le plus sombre et sur la moitié du plan
utile, et si la salle l'atteint. La feuille d'une telle salle le dit dans ses notes.

## Contrôle

Le contrôle *Éclairage : salles et luminaires* du contrôle du projet nomme, dès qu'une
salle est préparée pour le calcul : un usage qui n'est pas dans le tableau, un plan
utile qui n'est pas sous le plafond, des luminaires hors du plan de leur salle, des
luminaires calculés seulement d'après leur flux lumineux et des luminaires qui restent
sombres.

Le contrôle nomme aussi le mobilier et les zones de travail dont le centre se trouve
hors du plan de leur salle.

Le contrôle nomme aussi les observateurs qui se trouvent hors du plan de leur salle.

Le contrôle *Éclairage de secours : chemins d'évacuation, zones antipanique et zones de
travail à haut risque* nomme un chemin d'évacuation trop sombre sur son axe ou sa bande
centrale ou trop inégal, un chemin qui passe hors des salles de son niveau, une sortie,
un coude ou une porte sans bloc de secours à moins de 2 m, une zone antipanique trop
sombre ou trop inégale et une zone de travail à haut risque qui ne garde pas sa
lumière.

Le contrôle *Lumière du jour : salles qui demandent un facteur de lumière du jour*
nomme une salle avec un facteur de lumière du jour saisi parmi ses entrées qui n'a
aucune fenêtre vers le ciel ou ne l'atteint pas sur la moitié de son plan utile. Ce
que seul un usage demande ne donne aucun avertissement : le rapport dit si c'est
atteint.

## Ligne de commande

Tout ce que fait l'espace de travail est une commande de la
[ligne de commande](../command-line.md) et du serveur MCP :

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

`list_lighting` liste les salles avec leurs entrées et leurs luminaires,
`set_luminaire` déplace, suspend ou tourne un luminaire, et `calculate_lighting` avec
`--points` donne aussi la valeur à chaque point de la grille.

`add_furniture`, `set_furniture` et `delete_furniture` placent du mobilier dans une
salle, le modifient et le retirent, `add_task_area`, `set_task_area` et
`delete_task_area` font de même pour les zones de travail, et `calculate_lighting`
donne les valeurs de chaque zone de travail.

`add_observer`, `set_observer` et `delete_observer` placent des observateurs dans une
salle, les modifient et les retirent, `set_room_lighting` avec `--ugr_limit` fixe la
limite de la salle, et `calculate_lighting` donne l'indice d'éblouissement de la salle
avec sa limite, sa plus mauvaise place et chaque observateur.

`add_escape_route`, `set_escape_route` et `delete_escape_route` ajoutent un chemin
d'évacuation au niveau d'une salle, le modifient et le retirent ; `set_room_lighting`
avec `--open_area`, `add_task_area` et `set_task_area` avec `--high_risk` et
`set_luminaire` avec `--emergency`, le flux lumineux d'un module de secours, disent ce
qui est demandé et ce qui est allumé ; `calculate_emergency_lighting` donne les chemins
et les salles avec leur lumière en fonctionnement de secours.

`calculate_daylight` donne le facteur de lumière du jour d'une salle ou de toutes les
salles avec ses fenêtres, avec `--points` en chaque point de la grille ; `set_glazing`
définit le vitrage et le cadre d'une fenêtre par l'identifiant que `list_lighting`
affiche, et `set_room_lighting` avec `--daylight_factor`, `--glass_dirt` et
`--wall_thickness` ce que la salle demande, la salissure de son vitrage et l'épaisseur
de ses murs extérieurs. `set_daylight` définit l'éclairement extérieur et la médiane
de l'éclairement extérieur du terrain, et `calculate_with_daylight` donne les salles
avec leurs luminaires et la lumière du jour ensemble, avec `--outside` pour un autre
éclairement extérieur.

`set_daylight` avec `--month`, `--day`, `--time`, `--sky` et `--zone` (ou
`--zone_of_longitude`) définit le moment du terrain. `sun_position` indique où se
trouve alors le soleil – ou en un lieu, à une date et à une heure indiqués –, avec son
lever et son coucher, et `calculate_daylight_at_moment` donne les salles en lux sous
le soleil et le ciel du moment, avec leurs taches de soleil, les heures de soleil de
ce jour et l'éblouissement par les fenêtres (`glare` : la probabilité d'éblouissement
par la lumière du jour et sa classe à la place la plus défavorable et à chaque
observateur).

`set_blind` donne à une fenêtre – avec `--id` – ou à chaque fenêtre d'une salle
donnant sur le ciel – avec `--room` – un store : un store courant avec `--preset`
(`screen`, `roller_blind`, `blackout`, `venetian_25`, `louvres_80`) ou un store de
`--kind fabric` avec `--transmittance` et `--openness` ou de `--kind slats` avec
`--width`, `--spacing`, `--angle` et `--reflectance` ; `--lowered` indique de combien
il est descendu, 0 à 1, et `--remove` l'enlève. `list_lighting` montre le store de
chaque fenêtre.

`import_weather` lit un fichier météo (EPW) comme année météorologique du terrain ;
`set_weather` prend son texte (`--content`, `--file`), compose une année avec
`--synthetic` – à `--latitude` et `--longitude`, ou au lieu du terrain – ou enlève
l'année avec `--remove`. `calculate_daylight_year` donne l'autonomie en lumière du
jour, les parts des heures trop sombres, utiles et trop claires, les heures de soleil,
les heures avec les stores descendus, la moyenne de chaque mois et la part des heures
d'éblouissement par les fenêtres (`glare`) d'une salle ou de chaque salle, avec `--points` en chaque point de la grille ; `set_room_lighting` avec
`--blinds_fixed` laisse les stores d'une salle comme réglés toute l'année.

## L'exemple

Le projet d'exemple *19 · Éclairage de bureaux* (`office_lighting`) a un bureau
paysager, un couloir et une salle de réunion sur un niveau : des panneaux LED avec leur
propre distribution lumineuse dans les bureaux, des downlights dans le couloir, chaque
salle avec le champ que *Disposer* lui donne, le plan d'installation du niveau et le
rapport des salles comme pages.

Le bureau est meublé de deux blocs de bureaux et d'une étagère, la salle de réunion de
sa table ; chaque bureau et la table sont une zone de travail qui atteint ce que sa
salle demande.

À chaque bureau du bureau paysager est assis un observateur qui regarde par-dessus.
Les panneaux ont un diffuseur à prismes contre l'éblouissement : l'indice reste sous
UGR 19, aux observateurs du bureau et aux places supposées de la salle de réunion.

Quand le secteur tombe, des modules de secours gardent allumés un panneau sur deux du
bureau avec 300 lm et les downlights du couloir avec 150 lm. Le bureau est une zone
antipanique, et un chemin d'évacuation en sort par sa porte et longe le couloir jusqu'à
l'entrée ; tous deux atteignent ce qui est demandé.

De jour, les fenêtres du bureau – un bandeau dans un mur et une fenêtre dans le mur
voisin – et de la salle de réunion donnent à la moitié de leurs plans utiles plus que
les 2,2 % qui font 300 lx pour les 13 900 lx saisis comme médiane de l'éclairement
extérieur du terrain.

Le bâtiment se trouve à Berlin, les fenêtres du bureau au sud. Le moment du terrain
est le 21 mars à 10:00 sous un ciel dégagé : le soleil entre dans le bureau et dessine
ses taches sur le sol, et n'entre pas dans la salle de réunion du côté nord. Les trois
fenêtres au sud ont des stores vénitiens, descendus à moitié : les taches ne viennent
que des moitiés inférieures des fenêtres, et les lames envoient une partie du soleil
au plafond.

Le terrain a une année composée de jours typiques en son lieu. Sur cette année, la
lumière du jour seule donne au bureau les 500 lx qu'il demande pendant environ 60 % de
ses heures d'utilisation, ses stores descendus aux heures où le soleil éclaire les
tables ; la salle de réunion du côté nord les atteint pendant environ 40 %, et le
soleil n'y entre presque pas.

Au moment du terrain, l'éblouissement par les fenêtres reste imperceptible aux tables du
bureau, les stores à moitié descendus. Sur l'année, il gêne à la table la plus
défavorable pendant environ 4 % des heures d'utilisation, les stores descendus aux
heures de soleil ; dans la salle de réunion, qui n'en a pas, la place supposée la plus
proche de la fenêtre, tournée vers elle, l'a pendant environ 16 %.
