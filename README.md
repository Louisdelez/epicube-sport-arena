# Epicube Sport Arena

Football en voiture en duel 1 contre 1, écrit en Rust natif avec un rendu `wgpu` sur Vulkan.
Des voitures à réaction, un ballon géant, une arène fermée aux murs praticables : on saute,
on vole, on boost et on marque.

![Écran titre](docs/images/menu.png)

## Télécharger

Les versions pour Windows, macOS (Apple Silicon et Intel) et Linux sont dans les
[releases](https://github.com/Louisdelez/epicube-sport-arena/releases). Le jeu est aussi
disponible dans l'**Epicube Hub**, qui l'installe et le tient à jour.

Chaque archive contient le jeu (`epicube-sport-arena`) et le serveur dédié
(`epicube-sport-arena-server`).

## Jouer

L'écran titre propose :

| Mode | Description |
|---|---|
| Jouer contre le bot | match de 5 minutes contre l'ordinateur |
| Jeu libre | seul sur le terrain, pour s'entraîner |
| Héberger une partie | votre jeu devient le serveur ; l'écran affiche l'adresse à donner à l'adversaire |
| Rejoindre une partie | saisissez l'adresse de l'hôte (par exemple `192.168.1.20`) |

Les parties en réseau passent par le port UDP **47800**. Sur un même réseau local, rien
n'est à régler ; à travers Internet, l'hôte doit ouvrir ce port sur sa box.

![Match](docs/images/match.png)

### Commandes

| Action | Clavier / souris | Manette |
|---|---|---|
| Accélérer / reculer | W / S | gâchette droite / gauche |
| Tourner | A / D | stick gauche |
| Sauter, double saut, flip | Espace ou clic droit | A |
| Boost | Maj gauche ou clic gauche | B |
| Dérapage et tonneau libre en l'air | Ctrl gauche ou C | X |
| Tonneau | Q / E | LB / RB |
| Caméra ballon | F ou Tab | Y |
| Menu | Échap | Start |

Les touches sont lues par position : sur un clavier AZERTY, W/A/S/D se trouvent en Z/Q/S/D.
Le détail des mécaniques (flips, aérien, boost, démolitions) est dans
[docs/jouer.md](docs/jouer.md).

## Serveur dédié

```bash
./epicube-sport-arena-server --port 47800
```

Le serveur fait autorité : il simule le match à 120 Hz et envoie l'état aux deux joueurs
60 fois par seconde. Dès que deux joueurs sont connectés, le coup d'envoi est donné.

## Compiler

```bash
cargo run --release -p epicube-sport-arena
```

Voir [docs/compiler.md](docs/compiler.md) pour les options en ligne de commande, les tests
et l'empaquetage.

## Documentation

- [Jouer](docs/jouer.md) : modes, commandes, mécaniques, règles du match
- [Architecture](docs/architecture.md) : simulation, physique, réseau, rendu
- [Compiler et publier](docs/compiler.md) : compilation, tests, archives, releases

## Licence

[MIT](LICENSE)
