# Fonctionnalités et idées

La liste de tout ce qu'on a fait, de ce qu'on peut tester, et des idées pour
plus tard. Une ligne par idée : on change son avancement au lieu d'en créer une
nouvelle.

Le tableau interactif (artifact « Fonctionnalités Ballistic Encounter ») fait
foi ; son bouton Markdown donne les tableaux ci-dessous pour remettre ce
fichier à jour.

- **Où** : *Par défaut dans le jeu* (toujours actif), *Option du salon (tout le
  monde)* (choisi dans le salon, en ligne et contre l'IA : carte, mode de jeu
  ou case à cocher) ou *À décider*.
- **Avancement** : 💡 Idée, 📌 À implémenter, 🔨 En cours, ✅ Implémenté, ❌ Écarté.
- **Taille** : S = quelques heures, M = une ou deux soirées, L = gros chantier.

## Physique et environnement

| Idée | Où | Avancement | Taille | Notes |
| --- | --- | --- | --- | --- |
| Gravité, tirs simultanés, flèches qui se percutent | Par défaut dans le jeu | ✅ Implémenté |  | Cœur du jeu. |
| Flèches plantées = obstacles pendant la manche | Par défaut dans le jeu | ✅ Implémenté |  |  |
| Vent par manche | À décider | ❌ Écarté | S | Remplacé par le vent qui change à chaque tour : plus de vent fixe pour toute la manche (choix de Louis, PR 45). |
| Gravité faible | À décider | ❌ Écarté | S | Gravité divisée par deux. Case retirée du salon (PR 41). |
| Vent qui change à chaque tour | Option du salon (tout le monde) | ✅ Implémenté | S | Vent qui change de force et de sens à chaque tour. Case « Vent » dans les options du salon (PR 72), cochée par défaut sur Collines et Montagne. Ignoré sur les cartes sans gravité vers le bas. |
| Frottement de l'air | Par défaut dans le jeu | ✅ Implémenté | S | Toujours actif, sur toutes les cartes et dans tous les modes, sans case (choix de Louis) : freinage en v², une flèche perd environ un quart de sa vitesse sur un long tir et retombe plus raide. L'arc tire à 40 m/s pour garder ~120 m de portée. PR 35. |
| Rebond sur la roche | Option du salon (tout le monde) | ✅ Implémenté | M | 3 zones grises par manche, les flèches y rebondissent (4 rebonds au plus). Case « Roche » dans les options du salon (PR 72), cochée par défaut sur Collines. |
| Gravité inversée en milieu de carte | Option du salon (tout le monde) | 💡 Idée | M | Bande verticale où les flèches remontent. |
| Chocs physiques entre flèches | Par défaut dans le jeu | ✅ Implémenté | M | Deux flèches qui se percutent rebondissent selon l'angle et le point d'impact, tournoient, puis se plantent (pointe en avant) ou se couchent. Une flèche déviée blesse encore si elle arrive pointe en avant. Dans le jeu de base, plus de case dans le salon. |
| Matières des obstacles (rochers durs) | Par défaut dans le jeu | ✅ Implémenté | M | Rochers et murs en pierre : la flèche tape dessus comme sur une autre flèche (rebond selon l'angle et le point d'impact, tournoie, retombe) au lieu de s'y planter. Troncs et feuillage en bois : la flèche s'y plante. L'explosive éclate sur la pierre. PR 39. |
| Brouillard que les flèches dissipent | Option du salon (tout le monde) | 💡 Idée | L | Un brouillard (particules, effet volumétrique) cache plus ou moins les autres archers ; chaque flèche qui le traverse le dissipe peu à peu sur son passage. |
| Options cochables (vent, obstacles, roche) | Option du salon (tout le monde) | ✅ Implémenté | S | Ligne « Options » sous la carte dans le salon : Vent, Obstacles, Roche, cochés en plus du mode de jeu (ne font pas passer en Perso, gardés quand on change de mode). Choisir une carte coche ses options par défaut, puis on les change. En carte aléatoire, les options cochées valent pour toutes les manches. PR 72. |

## Règles du match

| Idée | Où | Avancement | Taille | Notes |
| --- | --- | --- | --- | --- |
| 3 PV, chrono 15 s, 3 manches gagnantes, double KO = nulle | Par défaut dans le jeu | ✅ Implémenté |  | Règles de base. Les PV dépendent du mode : 3 PV en mode Ballons, 1 PV en Deathmatch (mort subite). |
| Mort subite (1 PV) | Option du salon (tout le monde) | ✅ Implémenté | S | Modificateur du salon, coché dans le mode Deathmatch : 1 PV, la première touche gagne la manche. |
| Chrono éclair (5 s) | Option du salon (tout le monde) | 💡 Idée | S | Demande de passer la durée au serveur par salon. |
| Bonus tête (2 dégâts) | Option du salon (tout le monde) | 💡 Idée | S | Écarté au jalon 1, à retester en option. |
| Deux flèches par tour | Option du salon (tout le monde) | ✅ Implémenté | M | Modificateur du salon (case « Deux flèches ») : la seconde part 0,3 s après, avec le même réglage. |
| Flèches plantées retirées à chaque tour | Option du salon (tout le monde) | ❌ Écarté | S | Pas d'obstacles qui s'accumulent. |
| Match en 1 manche / en 5 manches | Option du salon (tout le monde) | 💡 Idée | S | Plutôt un réglage qu'une case. |
| Mode « Crescendo » (de plus en plus de flèches) | Option du salon (tout le monde) | ✅ Implémenté | M | Case « Crescendo », cochée dans Deathmatch : 1 flèche par tir, puis une de plus tous les 5 tirs de la manche (8 au plus), en gerbe comme le shotgun ; le compte repart à 1 à chaque manche. Petites flèches en haut à gauche avec « +1 dans N tirs ». PR 70. |
| Mode armée (3 archers par joueur) | Option du salon (tout le monde) | 💡 Idée | L | Chaque joueur a 3 archers qui tirent tous en même temps (une visée par archer) ; il faut abattre toute l'armée adverse. |
| Modes de jeu (Deathmatch, Ballons, Perso) | Par défaut dans le jeu | ✅ Implémenté | M | Un mode = un lot de modificateurs. Deathmatch (par défaut) : 1 PV, crescendo, une flèche spéciale au hasard à chaque manche. Ballons : 3 PV, les ballons donnent les flèches spéciales. Cocher ou décocher une case passe en Perso. Les options (vent, roche, obstacles) se cochent à part (PR 72). PR 66, 68. |

## Visée et aides

| Idée | Où | Avancement | Taille | Notes |
| --- | --- | --- | --- | --- |
| Visée glisser-relâcher, courbure de l'arc = charge | Par défaut dans le jeu | ✅ Implémenté |  |  |
| Trace du dernier tir | Par défaut dans le jeu | ✅ Implémenté |  |  |
| Aperçu de trajectoire | À décider | ❌ Écarté | S | Retiré : seul l'aperçu court reste (choix de Louis, PR 45). |
| Aperçu limité (début de la courbe seulement) | Par défaut dans le jeu | ✅ Implémenté | S | Toujours affiché en duel : les 0,6 premières secondes du vol. Plus de case dans le salon. PR 45. |
| Voir la flèche adverse en vol de l'autre côté | Par défaut dans le jeu | 💡 Idée | S | Caméra qui suit les deux flèches. |
| Bulle pour les flèches sorties de l'écran | Par défaut dans le jeu | ✅ Implémenté | S | Quand une flèche en vol sort de l'écran, une bulle au bord, cerclée de la couleur du tireur, montre la flèche, son orientation et sa distance au bord en mètres. Des flèches proches du même tireur partagent une bulle (« x3 »). Aussi à l'entraînement. |
| Jauge de force et repère du tir précédent | Par défaut dans le jeu | ✅ Implémenté | S | Toujours affichée en duel : pendant la visée, barre de force en % sous l'archer, avec un repère (et sa valeur) à la force du dernier tir parti. PR 40, par défaut depuis PR 45 (plus de case). |

## Flèches spéciales

| Idée | Où | Avancement | Taille | Notes |
| --- | --- | --- | --- | --- |
| Flèche lourde (plus lente, 2 dégâts) | À décider | ❌ Écarté | M | Retirée complètement du jeu (décision de Louis du 17/12, PR 61) : plus de case ni de code. L'ancienne case « Flèche lourde » est ignorée. |
| Flèche explosive (dégâts de zone) | Option du salon (tout le monde) | ❌ Écarté | M | Remplacée par la flèche explosive à souffle (PR 34). |
| Flèche fantôme (traverse tout sauf le sol et les archers) | Option du salon (tout le monde) | 💡 Idée | S | Nouvelle version (idée de Louis du 16/12) : traverse les obstacles, les flèches et les flèches plantées, mais se plante quand même dans le sol et touche les adversaires. Permet de passer derrière un mur ou un rocher. L'ancienne version (elle ne percutait que les autres flèches) avait été écartée. |
| Flèche bouclier (parer les flèches adverses) | Option du salon (tout le monde) | 💡 Idée | M | Plus grosse hitbox ; en vol, elle repousse les flèches qui la croisent, qui rebondissent dessus. Sert à parer un tir en croisant sa trajectoire. Se sert des chocs physiques entre flèches déjà en place. |
| Flèche de téléportation | Option du salon (tout le monde) | ✅ Implémenté |  | Case « Flèche téléportation » : l'archer apparaît là où elle se plante, à la fin du tour. |
| Flèche rebondissante | Option du salon (tout le monde) | ✅ Implémenté |  | Case « Flèche rebondissante » : rebondit sur le sol, les obstacles et les flèches plantées en gardant 95 % de sa vitesse (12 rebonds au plus). |
| Mode flèche absolue | Option du salon (tout le monde) | ✅ Implémenté |  | C'est le mode Deathmatch (par défaut, PR 66) : une flèche spéciale tirée au sort à chaque manche parmi les cinq, la même pour tous. En Perso : cocher des flèches spéciales sans les ballons. |
| Bonus à tirer (petits ballons) | Option du salon (tout le monde) | ✅ Implémenté |  | Mode Ballons (3 PV) ou case « Ballons bonus » : 2 ballons qui repoussent à chaque tour ; en percer un donne une flèche spéciale pour le tir suivant, tirée parmi les flèches cochées (toutes si aucune). Toujours à l'écran en vue d'ensemble et à égale distance des archers. Entre deux tours, ils se déplacent de 1 à 4 m et la vue d'ensemble les montre 1,6 s, entourés, avant la visée. |
| Flèche shotgun | Option du salon (tout le monde) | ✅ Implémenté | M | Case « Flèche shotgun » : 5 flèches en cône (0,2 rad, environ 11°), 1 PV chacune ; les flèches d'une gerbe ne se percutent pas entre elles. PR 34. |
| Flèche explosive (feu puis souffle) | Option du salon (tout le monde) | ✅ Implémenté | M | Double explosion (PR 67), une seule fois par flèche : d'abord le feu (2 m, 1 PV à chaque archer dedans, tireur compris ; pas en plus d'une touche directe), puis le souffle (5 m) qui repousse les archers jusqu'à 8 m, dévie les flèches en vol et arrache les flèches plantées. PR 34, 67. |
| Flèche boomerang | À décider | ❌ Écarté | M | Partait vite, faisait demi-tour et revenait vers son tireur (PR 50, 61). Retirée du jeu (choix de Louis). |
| Flèche trou noir | Option du salon (tout le monde) | ✅ Implémenté | M | Case « Flèche trou noir » (aussi dans Deathmatch et les ballons). Elle attire les flèches qui bougent jusqu'à 12 m (≈ 125 m/s² à 2 m, 20 m/s² à 5 m), avale celles qui passent à moins de 0,7 m, et pèse 6 fois plus dans les chocs. Les ballons dérivent vers elle ; un ballon avalé compte comme percé par son tireur (il gagne la flèche spéciale) ; quand elle se plante, les archers à moins de 12 m glissent vers elle (jusqu'à 9 m tout près), et celui qui est aspiré jusqu'au bord du trou (parti à moins de ~6,5 m) perd 1 PV (choix de Louis). Un trou noir qui touche un archer se referme dans sa cible. Plantée, elle attire encore jusqu'à la fin du tour puis s'éteint (choix de Louis). Les trous noirs ne s'attirent pas entre eux. PR 74 puis plus forte. |
| Flèche éclair | Option du salon (tout le monde) | 💡 Idée | M | Quand elle se plante, un éclair tombe du ciel sur elle ; l'électricité saute de flèche en flèche (plantées à proximité) et électrocute les archers dans le coin. |
| Téléportation dès que la flèche touche le sol | Option du salon (tout le monde) | 💡 Idée | S | Changement de la flèche de téléportation : le tireur est téléporté au moment où elle touche le sol, plus à la fin du tour. Si elle se plante avant que la flèche adverse arrive, on esquive. |
| Ballons piégés (bombe à fragmentation) | Option du salon (tout le monde) | 💡 Idée | M | Idée de Louis (17/12) : des ballons un peu différents à l'œil des ballons bonus ; percé par une flèche, un ballon piégé éclate comme une bombe à fragmentation et tire plein de flèches dans toutes les directions. Très dangereux. |

## Déplacement et carte

| Idée | Où | Avancement | Taille | Notes |
| --- | --- | --- | --- | --- |
| Positions et collines aléatoires à chaque manche | Par défaut dans le jeu | ✅ Implémenté |  | Toujours une nouvelle carte à chaque manche. En ligne, la première manche se joue sur la carte choisie dans le salon (PR 46). |
| Se déplacer / se baisser | Option du salon (tout le monde) | ❌ Écarté | M | Petit pas à gauche ou à droite pendant la préparation. |
| Obstacles sur la carte (rochers, murs, arbres) | Option du salon (tout le monde) | ✅ Implémenté | M | 2 obstacles (rocher, mur ou arbre) entre les archers, sur chaque carte. Case « Obstacles » dans les options du salon (PR 72), cochée par défaut sur Collines et Grotte. Visibles dans l'aperçu du salon ; « Autre tirage » en tire d'autres. |
| Lapins et oiseaux sur Collines | Par défaut dans le jeu | ✅ Implémenté | M | 3 lapins et 2 oiseaux par manche. Touché, l'animal meurt et arrête la flèche : ils tombent ensemble. Environ une flèche sur six parmi celles qui passent près de l'adversaire. Un lapin effrayé se cache dans un terrier, où rien ne le touche. Les oiseaux se posent sur les arbres et le toit, et s'envolent quand une flèche passe près d'eux. |
| Glace et marmottes sur Montagne | Par défaut dans le jeu | ✅ Implémenté | M | Une plaque de glace par versant : une flèche qui arrive en biais glisse, puis repart au bout, et blesse toujours. L'explosive explose, la rebondissante rebondit. 3 marmottes par manche, qui plongent sous la neige quand une flèche tombe près d'elles ; touchées, elles arrêtent la flèche. |
| Sapins enneigés sur Montagne | Par défaut dans le jeu | ✅ Implémenté | S | 5 sapins à deux joueurs, un de plus par joueur en plus. Solides et inflammables comme tous les arbres ; touchés, ils perdent leur neige. |
| Stalactites, champignons et chauves-souris dans la Grotte | Par défaut dans le jeu | ✅ Implémenté | L | Une stalactite touchée tremble, tombe et enlève 1 PV à l'archer dessous. Deux gros champignons renvoient toutes les flèches, sauf l'explosive (case « Obstacles »). 3 chauves-souris dorment à la voûte et s'envolent au passage d'une flèche ; touchées, elles l'arrêtent. |
| Orbites, atmosphères et moutons sur Planètes | Par défaut dans le jeu | ✅ Implémenté | M | Une flèche qui longe une planète à peu près à la bonne vitesse se cale en orbite au-dessus des têtes, puis redescend après 20 s de vol. L'air ne freine que dans l'atmosphère (2,5 m autour de chaque planète), jamais dans l'espace. 3 moutons font le tour de leur planète ; touchés, ils arrêtent la flèche. |
| Boules et cubes qui bougent sur Cube | Par défaut dans le jeu | ✅ Implémenté | L | Entre les archers : une pile de cubes et deux boules, ou une grosse boule. Les flèches et les explosions les poussent, le trou noir les attire ; un archer percuté assez fort perd 1 PV et est projeté. Ils gardent leur place d'un tour à l'autre. |
| Coffre à jouets et souris mécaniques sur Cube | Par défaut dans le jeu | ✅ Implémenté | M | L'intérieur d'un coffre à jouets : murs et plafond en coussins qui s'écrasent aux rebonds (les rebonds ne changent pas), jouets pâles en simple décor. 3 souris mécaniques courent sur le parquet ; touchées, elles arrêtent la flèche. |
| Monde répété et poissons volants sur Boucle | Par défaut dans le jeu | ✅ Implémenté | M | Les bords qui se rejoignent ont la même couleur, et le monde se répète en pâle autour de la boîte. Cascade sans fin en simple décor. Un banc de 5 poissons volants traverse la carte ; touché, un poisson arrête la flèche. |
| Mer de nuages, mouettes et baleine sur Îles flottantes | Par défaut dans le jeu | ✅ Implémenté | M | Montgolfières et cerisiers pâles au loin, cerf-volant qui montre le vent, île touchée qui s'enfonce un peu, baleine qui remonte là où une flèche est tombée : simple décor. 3 mouettes planent entre les archers ; touchées, elles arrêtent la flèche. |
| Mare sur Collines | Par défaut dans le jeu | ✅ Implémenté | M | Deux manches sur trois, entre les archers. La flèche fait plouf et coule : elle ne rebondit plus et n'explose plus. |
| Torches et feu sur Collines | Par défaut dans le jeu | ✅ Implémenté | L | Une flèche qui traverse une torche s'allume. Elle fait toujours 1 PV, mais l'herbe brûle là où elle tombe, et un arbre brûlé laisse passer les flèches. |
| Petite maison sur Collines | Par défaut dans le jeu | ✅ Implémenté | M | Une manche sur deux, à la place d'un obstacle. Son toit de chaume brûle : les flèches passent ensuite entre les poutres, les murs restent. |
| Muret qui casse | Par défaut dans le jeu | ✅ Implémenté | M | Une flèche forte (22 m/s ou plus) ou une explosion fait tomber le haut du muret pour le reste de la manche. Une flèche lente ricoche. Sur toutes les cartes qui ont des murets. |
| Archers en hauteur (tours, falaises) | Option du salon (tout le monde) | 💡 Idée | M |  |
| Terrain destructible | Option du salon (tout le monde) | 💡 Idée | L |  |
| Portails de téléportation | Option du salon (tout le monde) | 💡 Idée | M | Une flèche qui traverse un portail ressort par le portail jumeau, avec le même angle et la même vitesse. |

## Cartes

Le type de carte se choisit dans le salon, et chaque carte apporte ses
réglages (voir « Cartes : comment ça marche » plus bas).

Décor et identité visuelle de chaque carte : fichiers d'idées dans
[docs/cartes/](cartes/README.md).

| Idée | Où | Avancement | Taille | Notes |
| --- | --- | --- | --- | --- |
| Choisir la carte dans le salon | Par défaut dans le jeu | ✅ Implémenté | M | Un bouton avec un petit dessin par type de carte (PR 68) ; la carte choisie est le fond du salon, avec les archers, la roche et les obstacles déjà dessus, et glisse quand elle change. Choisir une carte coche ses options par défaut (vent, roche, obstacles), qu'on peut changer (PR 72). Synchronisé par le serveur. PR 33, 66, 68. |
| Autre tirage de la carte (nouvelle graine) | Par défaut dans le jeu | ✅ Implémenté | S | Bouton « Autre tirage » (un dé) au bout de la description de la carte : tire une autre carte du même type (terrain, places des archers, obstacles, roche) jusqu'à en trouver une qui plaît. Elle sert à la première manche, puis une nouvelle carte à chaque manche. PR 46, renommé PR 68. |
| Collines | Par défaut dans le jeu | ✅ Implémenté |  | La carte d'origine : des collines douces. Carte par défaut. |
| Montagne | Option du salon (tout le monde) | ✅ Implémenté | S | Une haute montagne entre chaque paire d'archers voisins : il faut tirer en cloche. PR 33. |
| Cube (boîte fermée) | Option du salon (tout le monde) | ✅ Implémenté | S | Sol plat, deux murs et un plafond à 22 m : les flèches y rebondissent (4 rebonds au plus). PR 33. |
| Monde carré | À décider | ❌ Écarté | L | Retiré (PR 49) : on n'arrivait pas à se toucher. Remplacé par la grosse planète. |
| Grosse planète | À décider | ❌ Écarté | M | Une seule grosse planète avec des montagnes, archers aux antipodes (PR 49, 64). Retirée après essais : pas assez convaincante. |
| Carte « planètes » | Option du salon (tout le monde) | ✅ Implémenté | L | Chaque archer sur sa planète, plus 1 à 3 petites planètes au hasard (3 à 5 en duel, PR 64) ; chaque planète attire les flèches. Une flèche lente retombe ou se met en orbite, une rapide s'échappe en se courbant ; elle reste visible jusqu'au bord de l'écran (PR 65), 60 s de vol au plus, animation accélérée après 10 s. PR 36. |
| Planètes : 3 à 5 planètes au lieu de 4 à 5 | Option du salon (tout le monde) | ✅ Implémenté | S | En duel, 1 à 3 petites planètes en plus de celles des archers : 3 à 5 planètes (avant 4 ou 5). PR 64. |
| Carte « Boucle » (les bords se rejoignent) | Option du salon (tout le monde) | ✅ Implémenté | M | Des îlots flottants dans une boîte sans bord : ce qui sort à gauche revient par la droite, ce qui sort en haut revient par le bas (et inversement). On peut toucher l'adversaire « par l'autre côté » ; une flèche ratée retombe d'en haut, de plus en plus vite, et se perd au bout de 10 s de vol. Bords de la boîte en couleur. L'IA touche 20 fois sur 20. PR 62. |
| Plateformes | À décider | 💡 Idée | M | Plateformes en l'air que les flèches ne peuvent pas traverser ; les archers peuvent être posés dessus. |
| Canyon | À décider | 💡 Idée | S | Deux falaises séparées par un gouffre : une flèche trop courte tombe dans le vide. |
| Îles flottantes | Option du salon (tout le monde) | ✅ Implémenté | M | Archers sur des îlots à des hauteurs différentes, d'autres îlots entre eux, rien dessous : une flèche ratée tombe dans le vide. PR 36. |
| Grotte | Option du salon (tout le monde) | ✅ Implémenté | M | Collines sous un plafond rocheux irrégulier (20 à 24 m) avec 6 à 10 stalactites, plus une par archer : les flèches se plantent dans la voûte (une flèche qui tournoie y rebondit comme sur la pierre). Au moins 10 m libres sous le plafond, 14 m au-dessus des archers ; ballons toujours dessous. L'IA touche 20 fois sur 20. PR 62. |
| Carte aléatoire | Option du salon (tout le monde) | ✅ Implémenté | S | Bouton « Aléatoire » avec les types de carte : chaque manche tire un autre type au hasard (jamais deux fois de suite le même), avec une nouvelle carte. La 1re manche est celle montrée en fond du salon. Le tirage vient de la graine du match : tous les joueurs ont la même carte. En jeu, en haut à gauche : « Carte : Cube (aleatoire) ». PR 57. |

## En ligne et social

| Idée | Où | Avancement | Taille | Notes |
| --- | --- | --- | --- | --- |
| Salons par code | Par défaut dans le jeu | ✅ Implémenté |  | Serveur Render. Plus de bouton Revanche depuis PR 66 : en fin de match, tout le monde revient au salon, d'où on relance ou on quitte. |
| Mécaniques à cocher dans le salon | Par défaut dans le jeu | ✅ Implémenté |  | Aujourd'hui : 10 modificateurs à cocher sous le mode de jeu (règles en cases, flèches spéciales et ballons avec leur dessin), synchronisés entre les joueurs. PR 66, 68, 71. |
| Changer les réglages entre deux matchs | Par défaut dans le jeu | ✅ Implémenté | S | En fin de match : écran de victoire, puis un clic ramène tout le monde au salon (même code) pour changer carte, mode et modificateurs. Plus de boutons Revanche ni Réglages (PR 66, 69). |
| Matchmaking automatique | Par défaut dans le jeu | 💡 Idée | M |  |
| Pseudo | Par défaut dans le jeu | ✅ Implémenté | S | Champ sur l'écran Duel en ligne, gardé dans le navigateur ; affiché au-dessus des archers et dans le score. PR 21. |
| Compte joueur | Par défaut dans le jeu | 💡 Idée | M | Se connecter pour garder son pseudo et ses résultats. |
| 3-4 joueurs | Par défaut dans le jeu | ✅ Implémenté | L | Salon de 2 à 4 joueurs : le match part quand tous sont prêts, carte élargie au-delà de deux, chacun pour soi. Un départ en plein match ferme le salon. |
| Spectateurs | Par défaut dans le jeu | 💡 Idée | M | Début : à 3-4 joueurs, un joueur éliminé regarde la fin de la manche (PR 24). |
| Couleur choisie par chaque joueur | Par défaut dans le jeu | 💡 Idée | S | Dans le salon, chacun choisit sa couleur pour se personnaliser. |
| Une couleur par archer | Par défaut dans le jeu | ✅ Implémenté | S | Chaque joueur a sa couleur : stickman, pseudo et score. PR 30. |
| Salon rangé par thèmes | Par défaut dans le jeu | ✅ Implémenté | M | Tout sur une seule page : à gauche une grille de chapeaux (personnage) ; au centre la carte (un dessin par type, « Autre tirage »), puis le mode de jeu et ses modificateurs (règles en cases, flèches spéciales avec leur dessin). Souris ou clavier (flèches vers la case voisine, Entrée ou Espace). Même écran contre l'IA. PR 45-46, 66, 68, 71. |
| Personnages (chapeaux) | Par défaut dans le jeu | ✅ Implémenté | S | 5 personnages : Archer (tête nue), Rôdeur, Chevalier, Viking, Sorcier. Pour l'instant seulement un couvre-chef, sans effet sur la partie. Choisi en premier dans le salon (grille d'icônes), visible en jeu. PR 66, 68. |

## Plateformes et présentation

| Idée | Où | Avancement | Taille | Notes |
| --- | --- | --- | --- | --- |
| Jeu dans le navigateur (WebAssembly) | Par défaut dans le jeu | ✅ Implémenté |  | GitHub Pages. |
| Entraînement, contre l'IA | Par défaut dans le jeu | ✅ Implémenté |  |  |
| Mobile (visée au doigt) | Par défaut dans le jeu | ✅ Implémenté | M | Jouable sur téléphone en paysage : visée au doigt, zoom adapté à l'écran, clavier virtuel pour le pseudo et le code du salon, écran gardé allumé. PR 48. |
| Visuel amélioré (décor, animations) | Par défaut dans le jeu | 💡 Idée | M |  |
| Sons | Par défaut dans le jeu | ✅ Implémenté | M | Ambiance de Collines (feuilles, oiseaux, feu), tir, flèche qui siffle près d'un archer, impacts, flèches spéciales, animaux, début de manche et victoire. Tout est fabriqué dans le navigateur. Peu de sons à la fois. On coupe le son au menu, dans la pause ou avec M. |
| Mode à deux sur le même écran | À décider | ❌ Écarté |  | Décision : chaque joueur a son écran et sa souris. |
| Mode développeur | À décider | ❌ Écarté | S | Fusionné dans le salon normal (demande de Louis) : toutes les cases et cartes pour tout le monde, « Contre l'IA » ouvre toujours le salon local. L'adresse ?dev ne fait plus rien. PR 27, retiré ensuite. |
| Numéro de version | Par défaut dans le jeu | ✅ Implémenté | S | Discret, en bas à droite de l'écran. PR 19. |
| Traduction anglaise (choix de langue) | Par défaut dans le jeu | ✅ Implémenté | M | Tout le jeu en français ou en anglais. Deux petits drapeaux (France / Royaume-Uni) en bas du menu principal ; une fois la partie lancée, on ne peut plus changer. Langue gardée dans le navigateur ; la première fois, celle du navigateur (français si elle commence par « fr », sinon anglais). PR 60. |
| Écran de victoire | Par défaut dans le jeu | ✅ Implémenté | S | Après la manche finale : le gagnant saute sur un podium, les autres archers applaudissent, une foule de petits archers en fond, confettis et feux d'artifice. Un clic ramène au salon. PR 69. |

## Mécaniques activables : comment ça marche

Dans le duel en ligne, après avoir créé ou rejoint un salon (2 à 4 joueurs),
tous les réglages sont sur la même page. À gauche, une petite grille de
**chapeaux** (sans nom) : chacun choisit le sien, sans effet sur la partie.
Au centre : la **carte** (un dessin et un nom par type), avec en dessous sa
description et le bouton « Autre tirage » (un dé) qui régénère la carte du
même type, et la ligne **Options** (vent, obstacles, roche) ; puis le **mode de jeu** et ses **modificateurs**, des cases à
cocher toujours visibles.

Un mode de jeu est un lot de modificateurs : Deathmatch (mort subite,
crescendo et les cinq flèches spéciales) ou Ballons (ballons bonus seuls). Cocher ou décocher
une case passe en mode « Perso » ; si les cases retombent sur celles d'un
mode, ce mode se rallume. Les options se cochent en plus du mode : elles ne
font pas passer en Perso et restent quand on change de mode. Choisir une
carte coche ses options par défaut. Le survol d'une case affiche son
explication.

On clique, ou on se déplace aux flèches du clavier (vers la case voisine dans
la direction) et on choisit avec Entrée ou Espace. Tout le monde peut
cliquer ; le serveur garde l'état et le renvoie à tous. Changer la carte, le
mode ou une case annule les « prêt ». En fin de match, un clic ouvre l'écran
de victoire, un second ramène tout le monde au salon (plus de revanche).

| Case | Effet |
| --- | --- |
| Vent | Un vent pousse les flèches ; il change de force et de sens à chaque tour. |
| Roche | 3 zones de roche grises par manche : les flèches y rebondissent. |
| Obstacles | 2 obstacles (rocher, mur ou arbre) entre les archers. |
| Mort subite | 1 PV : la première touche gagne la manche. |
| Crescendo | Une flèche de plus par tir tous les 5 tirs de la manche (8 au plus), en gerbe. |
| Deux flèches | Une seconde flèche part 0,3 s après la première, même réglage. |
| Flèche explosive | Feu de 2 m (1 PV, tireur compris), puis souffle de 5 m : repousse les archers (jusqu'à 8 m, tireur compris), dévie les flèches en vol, arrache les flèches plantées. Touche directe : 1 PV. |
| Flèche shotgun | 5 flèches en cône (0,2 rad), 1 PV chacune. |
| Flèche téléportation | Le tireur apparaît là où elle se plante (pas dans un archer), à la fin du tour. |
| Flèche rebondissante | Rebondit sur le sol, les obstacles et les flèches plantées en perdant très peu de vitesse (12 fois au plus). |
| Flèche trou noir | Attire les flèches en mouvement jusqu'à 8 m, avale celles qui passent à moins de 0,5 m ; plantée, attire encore jusqu'à la fin du tour. |
| Ballons bonus | 2 ballons en l'air, à égale distance des archers, qui se déplacent un peu et repoussent à chaque tour (montrés 1,6 s avant la visée) : en percer un donne une flèche spéciale au tir suivant. |

Toujours actifs, sans case : le frottement de l'air (freinage en v², 0,003 /m),
l'aperçu court (0,6 s de trajectoire) et la jauge de force avec le repère du
tir précédent. Les anciennes cases « Aperçu de
trajectoire », « Aperçu court », « Jauge de force », « Flèche lourde », « Flèche boomerang » et « Vent tournant »
sont retirées (un ancien « vent tournant » devient le vent).

**Flèches spéciales** : les cases « Flèche … » forment l'arsenal du
match. Sans les ballons, c'est le mode *flèche absolue* : toutes les flèches
d'une manche ont le même pouvoir, tiré au sort parmi les flèches cochées (une
seule cochée = toujours elle). Avec les ballons, les flèches restent normales
et chaque ballon percé donne une flèche tirée parmi celles cochées (parmi
toutes si aucune n'est cochée). Le pouvoir de ta prochaine flèche s'affiche
sous le chrono, et l'empennage prend sa couleur.

**3-4 joueurs** : chacun pour soi, le dernier debout gagne la manche. La carte
s'élargit de 45 m par joueur au-delà de deux. Si un joueur quitte en plein
match, le salon se ferme pour tous (avant le match ou une fois le match fini, il
libère juste sa place).

## Cartes : comment ça marche

Dans le salon, la carte choisie est dessinée en fond, avec les archers des
joueurs présents (les places libres en gris clair), et ce que les cases y
ajoutent : roche, obstacles, ballons. Un bouton avec un petit dessin par
type de carte ; l'ancienne glisse de côté pendant que la nouvelle arrive.
« Autre tirage » (le dé) tire une autre carte du même type (nouvelle graine, gardée
par le serveur) : c'est exactement la carte de la première manche (terrain,
places des archers, roche, obstacles). Les manches suivantes ont chacune une
nouvelle carte du même type. Avec « Aléatoire », le type aussi change à
chaque manche (tiré de la graine de la manche, différent du précédent). Tout le monde
peut changer de carte, le serveur renvoie le choix à tous et annule les
« prêt », comme pour les mécaniques. Après un match, on revient au salon avec
la même carte.

Choisir une carte coche ses options par défaut : Collines = vent, obstacles
et roche ; Montagne = vent ; Grotte = obstacles ; les autres rien. On peut
ensuite les cocher ou décocher. En carte aléatoire, les options cochées
valent pour toutes les manches (le vent est ignoré sans gravité vers le bas,
la roche et les obstacles sans sol).

Les obstacles (option « Obstacles ») : 2 par carte, chacun un rocher,
un muret de pierre ou un arbre tiré au sort, posé entre les archers à plus de
6 m d'eux (feuillage à 4 m) et à l'écart l'un de l'autre. Pierre (rocher, mur) : la flèche rebondit
dessus ; bois (tronc, feuillage) : elle s'y plante.

Toutes les cartes sont proposées dans le salon, en ligne comme dans le salon
local contre l'IA.

| Carte | Effet |
| --- | --- |
| Collines | Des collines douces (carte par défaut). |
| Montagne | Une montagne entre chaque paire d'archers voisins. |
| Cube | Sol plat, murs et plafond où les flèches rebondissent, cubes et boules à pousser sur l'autre. |
| Planètes | Archers sur des planètes qui attirent les flèches (orbites possibles ; une flèche reste tant qu'elle est en vue, 60 s de vol au plus, animation accélérée après 10 s). |
| Îles flottantes | Archers sur des îlots en l'air, rien dessous. |
| Boucle | Îlots dans une boîte sans bord : ce qui sort d'un côté revient de l'autre. |
| Grotte | Collines sous un plafond rocheux avec des stalactites. |
| Aléatoire | Un autre type de carte à chaque manche. |

Planètes et îles sont des cartes « de corps solides »
(`crates/core/src/bodies.rs`) : pas de sol continu, mais des disques et des
polygones convexes où les flèches se plantent comme dans le sol. Les archers
s'y tiennent le long de la normale de la surface (`Archer::up`), et la
gravité dépend de la position (`Gravity`). Le vent, la roche et les obstacles
n'y existent pas ; les ballons flottent entre les corps ; la flèche de
téléportation pose l'archer debout sur le corps touché. L'IA y essaie tout le
tour, pas seulement vers l'adversaire.

Sur les planètes, une flèche n'a pas de durée de vie fixe :
elle reste tant qu'elle est dans la vue élargie de la carte (corps et archers,
plus 16 m). Elle n'est perdue que si elle sort de cette vue après 6 s de vol
(avant, elle a le temps de revenir), ou si elle sort de la zone de jeu. Un
garde-fou de 60 s de vol termine le tour quand une flèche tourne sur une
orbite stable sans jamais sortir de la vue. Pour ne pas faire attendre, les
clients lisent le vol à vitesse normale pendant 10 s de vol simulé, puis de
plus en plus vite (+0,3× par seconde simulée : ×4 à 20 s, ×16 à 60 s). Une
minute de vol s'affiche en moins de 15 s ; le serveur attend la même durée
(`timing::flight_display`).

Pour en ajouter une :

1. `crates/core/src/maps.rs` : une variante dans `MapKind` (et dans
   `MapKind::ALL`), son identifiant, son nom, sa description et son niveau.
2. Sa génération : le sol dans `Terrain::generate`, ce qu'elle ajoute
   (montagnes, murs…) dans `World::duel`. Pour une carte sans sol continu,
   ses corps, sa gravité et les places des archers dans `bodies::layout`.
3. Si besoin, son cadrage dans `View::whole_map` et son dessin dans
   `crates/client/src/render.rs`.
4. Mettre à jour ce fichier, puis redéployer le serveur avec le site.

## Mécaniques : détails techniques

Une mécanique ne fait que modifier la `Config` du match : le serveur et les
clients calculent la même, et la simulation reste déterministe.

Pour en ajouter une :

1. `crates/core/src/rules.rs` : une variante dans `Mechanic` (et dans
   `Mechanic::ALL`), son identifiant, son nom, sa description.
2. Son effet dans `Rules::config_for` (un champ de `Config` à changer ou à
   créer), et ce qu'il fait dans `crates/core/src/world.rs`.
3. Si elle a besoin d'un affichage (comme l'indicateur de vent), dans
   `crates/client/src/duel.rs` ou `crates/client/src/render.rs`.
4. Mettre à jour ce fichier, puis redéployer le serveur (Render) en même temps
   que le site : sinon le serveur ne connaît pas la nouvelle case.
