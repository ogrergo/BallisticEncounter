# Ballistic Encounter

Duel d'archers en 2D, vue de côté. Les deux joueurs règlent en secret l'angle et
la force de leur tir, puis les flèches partent en même temps, soumises à la
gravité. En ligne, un salon accueille de 2 à 4 joueurs. Écrit en Rust, compilé
en WebAssembly pour jouer dans le navigateur.

Idées de fonctionnalités, statut de chacune et mécaniques activables dans le
salon en ligne : [docs/features.md](docs/features.md).

## Structure

| Dossier | Contenu |
| --- | --- |
| `crates/core` | Règles, physique, terrain. Aucune dépendance au moteur, testé avec `cargo test`. |
| `crates/proto` | Messages client ↔ serveur (JSON) et durées partagées. |
| `crates/server` | Serveur du jeu en ligne (axum, WebSocket) : salons par code de 2 à 4 joueurs, tours résolus côté serveur. |
| `crates/client` | Jeu [macroquad](https://github.com/not-fl3/macroquad), natif ou WebAssembly. |
| `web/` | Page HTML, chargeur `gl.js` qui lance le `.wasm`, plugin réseau `net.js` (WebSocket), téléphones `mobile.js` (taille d'affichage, clavier virtuel, plein écran), sons `sound.js` (fabriqués dans le navigateur, aucun fichier audio). |
| `.github/workflows/ci.yml` | Tests, build WASM et déploiement GitHub Pages à chaque push sur `main`. |

## Jouer

Clic maintenu puis glisser vers l'arrière pour viser (la longueur du glisser
donne la puissance), relâcher pour tirer. Clic droit ou Échap annule.
En duel, Échap ouvre le menu pause : reprendre, retour au salon (en ligne,
tout le monde y revient pour changer les réglages) ou quitter.
`N` : nouvelle carte, `R` : retirer les flèches plantées, `D` : debug.

## Lancer le jeu

```sh
cargo run -p ballistic-client      # version native, la plus rapide pour itérer
./serve.sh                         # version navigateur sur http://localhost:8000
cargo test -p ballistic-core       # tests de la logique
cargo run -p ballistic-server      # serveur en ligne sur ws://localhost:9000/ws
```

Pour jouer en ligne en local : lancer le serveur, `./serve.sh`, puis ouvrir
deux onglets sur http://localhost:8000 (le jeu cherche le serveur sur
`ws://localhost:9000/ws`, ou à l'adresse donnée par `?server=...`). Le site
publié utilise le serveur Render indiqué dans `web/config.js` (la variable
GitHub `BALLISTIC_SERVER`, si elle est définie, le remplace au déploiement).

### Coupures en ligne

- Un joueur coupé garde sa place : 2 min pendant un match, 45 s au salon, 5 min
  si plus personne n'est connecté (durées dans `Timing`, `crates/server/src/room.rs`).
  Les autres voient un maillon cassé à côté de son nom.
- `web/net.js` se reconnecte tout seul et reprend la place avec un jeton, même
  après un rechargement de la page ou un onglet fermé puis rouvert. En plein
  match, le serveur renvoie les tours joués et le client les rejoue.
- Le match continue pendant l'absence : le tour part sans le joueur coupé dès
  que les autres ont tiré (6 s d'attente au moins). À plus de deux, un départ
  n'arrête pas le match.

Le serveur se déploie avec le `Dockerfile` à la racine. L'hébergeur fournit le
port dans la variable `PORT`.

Pour le build WASM : `rustup target add wasm32-unknown-unknown`.

`web/gl.js` est copié tel quel depuis la crate `miniquad` (version utilisée par
macroquad, actuellement 0.4.11, fichier `js/gl.js`). À mettre à jour en même
temps que macroquad.
