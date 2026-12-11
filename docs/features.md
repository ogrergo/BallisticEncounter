# Fonctionnalités et idées

La liste de tout ce qu'on a fait, de ce qu'on peut tester, et des idées pour
plus tard. Une ligne par idée : on la déplace de statut au lieu d'en créer une
nouvelle.

## Statuts

| Statut | Sens |
| --- | --- |
| ✅ Fait | Dans le jeu, toujours actif. |
| 🎛️ Activable | Mécanique optionnelle, à cocher dans le salon en ligne (voir plus bas). |
| 🔨 En cours | Quelqu'un travaille dessus. |
| 💡 Idée | Pas encore commencé. |
| ❌ Écarté | Essayé ou discuté, pas retenu (on garde la raison). |

**Taille** : S = quelques heures, M = une ou deux soirées, L = gros chantier.
**Activable ?** : oui si l'idée peut devenir une case du salon (elle ne change
que les règles ou la physique d'un match), non si c'est un mode ou un écran.

## Physique et environnement

| Idée | Statut | Taille | Activable ? | Notes |
| --- | --- | --- | --- | --- |
| Gravité, tirs simultanés, flèches qui se percutent | ✅ Fait | | | Cœur du jeu. |
| Flèches plantées = obstacles pendant la manche | ✅ Fait | | | |
| Vent par manche | 🎛️ Activable | S | oui | Tiré au sort à chaque manche, affiché en haut à droite. |
| Gravité faible | 🎛️ Activable | S | oui | Gravité divisée par deux. |
| Vent qui change à chaque tour | 💡 Idée | S | oui | Variante plus chaotique du vent. |
| Frottement de l'air | 💡 Idée | S | oui | Les tirs longs perdent de la vitesse. |
| Rebond sur la roche | 💡 Idée | M | oui | Certaines zones du sol renvoient la flèche au lieu de la planter. |
| Gravité inversée en milieu de carte | 💡 Idée | M | oui | Bande verticale où les flèches remontent. |

## Règles du match

| Idée | Statut | Taille | Activable ? | Notes |
| --- | --- | --- | --- | --- |
| 3 PV, chrono 15 s, 3 manches gagnantes, double KO = nulle | ✅ Fait | | | |
| Mort subite (1 PV) | 🎛️ Activable | S | oui | La première touche gagne la manche. |
| Chrono éclair (5 s) | 💡 Idée | S | oui | Demande de passer la durée au serveur par salon. |
| Bonus tête (2 dégâts) | 💡 Idée | S | oui | Écarté au jalon 1, à retester en option. |
| Deux flèches par tour | 💡 Idée | M | oui | Tir en rafale, la seconde part 0,3 s après. |
| Flèches plantées retirées à chaque tour | 💡 Idée | S | oui | Pas d'obstacles qui s'accumulent. |
| Match en 1 manche / en 5 manches | 💡 Idée | S | oui | Plutôt un réglage qu'une case. |

## Visée et aides

| Idée | Statut | Taille | Activable ? | Notes |
| --- | --- | --- | --- | --- |
| Visée glisser-relâcher, courbure de l'arc = charge | ✅ Fait | | | |
| Trace du dernier tir | ✅ Fait | | | |
| Aperçu de trajectoire | 🎛️ Activable | S | oui | Écarté par défaut au jalon 1, gardé en option pour s'entraîner. |
| Aperçu limité (début de la courbe seulement) | 💡 Idée | S | oui | Compromis entre aide et difficulté. |
| Voir la flèche adverse en vol de l'autre côté | 💡 Idée | S | non | Caméra qui suit les deux flèches. |

## Flèches spéciales

| Idée | Statut | Taille | Activable ? | Notes |
| --- | --- | --- | --- | --- |
| Flèche lourde (plus lente, 2 dégâts) | 💡 Idée | M | oui | Choix de flèche avant le tir. |
| Flèche explosive (dégâts de zone) | 💡 Idée | M | oui | |
| Flèche fantôme (ne percute pas les autres flèches) | 💡 Idée | S | oui | |
| Bouclier : tirer pour parer au lieu d'attaquer | 💡 Idée | M | oui | Joue avec la collision des flèches. |

## Déplacement et carte

| Idée | Statut | Taille | Activable ? | Notes |
| --- | --- | --- | --- | --- |
| Positions et collines aléatoires à chaque manche | ✅ Fait | | | |
| Se déplacer / se baisser | 💡 Idée | M | oui | Petit pas à gauche ou à droite pendant la préparation. |
| Obstacles sur la carte (rochers, murs, arbres) | 💡 Idée | M | oui | Écarté au jalon 1 pour garder la carte lisible. |
| Archers en hauteur (tours, falaises) | 💡 Idée | M | oui | |
| Terrain destructible | 💡 Idée | L | oui | |

## En ligne et social

| Idée | Statut | Taille | Activable ? | Notes |
| --- | --- | --- | --- | --- |
| Salons par code, revanche | ✅ Fait | | | Serveur Render. |
| Mécaniques à cocher dans le salon | ✅ Fait | | | Synchronisées entre les deux joueurs. |
| Changer les mécaniques entre deux revanches | 💡 Idée | S | non | Aujourd'hui la revanche garde les mêmes. |
| Matchmaking automatique | 💡 Idée | M | non | |
| Pseudo / compte | 💡 Idée | M | non | |
| 3-4 joueurs | 💡 Idée | L | non | Le moteur gère déjà N archers, pas le serveur ni l'écran. |
| Spectateurs | 💡 Idée | M | non | |

## Plateformes et présentation

| Idée | Statut | Taille | Activable ? | Notes |
| --- | --- | --- | --- | --- |
| Jeu dans le navigateur (WebAssembly) | ✅ Fait | | | GitHub Pages. |
| Entraînement, contre l'IA | ✅ Fait | | | |
| Mobile (visée au doigt) | 💡 Idée | M | non | |
| Visuel amélioré (décor, animations) | 💡 Idée | M | non | |
| Sons | 💡 Idée | S | non | |
| Mode à deux sur le même écran | ❌ Écarté | | | Décision : chaque joueur a son écran et sa souris. |

## Mécaniques activables : comment ça marche

Dans le duel en ligne, après avoir créé ou rejoint un salon, chaque mécanique
est une case OUI / NON. Les deux joueurs peuvent cliquer ; le serveur garde
l'état et le renvoie aux deux, donc ils voient toujours la même chose.
Changer une case annule les « prêt » : le match part quand les deux joueurs ont
validé les mêmes règles. La revanche garde les mécaniques.

Une mécanique ne fait que modifier la `Config` du match : le serveur et les deux
clients calculent la même, et la simulation reste déterministe.

Pour en ajouter une :

1. `crates/core/src/rules.rs` : une variante dans `Mechanic` (et dans
   `Mechanic::ALL`), son identifiant, son nom, sa description.
2. Son effet dans `Rules::config` (un champ de `Config` à changer ou à créer).
3. Si elle a besoin d'un affichage (comme l'indicateur de vent), dans
   `crates/client/src/duel.rs`.
4. Mettre à jour ce fichier, puis redéployer le serveur (Render) en même temps
   que le site : sinon le serveur ne connaît pas la nouvelle case.
