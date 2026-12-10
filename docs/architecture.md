# Architecture

Le dépôt est un workspace Cargo de trois crates :

| Crate | Paquet | Rôle |
|---|---|---|
| `shared/` | `epicube-sport-arena-shared` | Simulation déterministe, constantes, protocole réseau, bot |
| `server/` | `epicube-sport-arena-server` | Serveur autoritaire : bibliothèque (utilisée par le jeu pour héberger) et exécutable dédié |
| `client/` | `epicube-sport-arena` | Fenêtre, rendu, interface, entrées, prédiction réseau |

## Simulation (`shared`)

La simulation avance par pas fixes de 1/120 s (`GameState::step`). Elle ne dépend ni du
temps réel ni de la machine : avec les mêmes commandes, elle donne le même résultat, ce qui
permet au client de rejouer ses commandes après une correction du serveur.

| Fichier | Contenu |
|---|---|
| `consts.rs` | Toutes les valeurs de gameplay (vitesses, sauts, boost, dimensions de l'arène) |
| `arena.rs` | Géométrie de l'arène, décrite par un champ de distance signé, et position des pastilles |
| `car.rs` | Physique de la voiture |
| `ball.rs` | Physique du ballon |
| `sim.rs` | Collisions voiture-ballon et voiture-voiture, pastilles, buts, déroulement du match |
| `state.rs` | État du jeu et commandes d'un joueur (`Input`) |
| `protocol.rs` | Messages client-serveur |
| `bot.rs` | Adversaire automatique |

**Arène.** Une seule fonction `sdf(p)` donne la distance signée à la surface : un
rectangle aux coins arrondis, des transitions courbes au sol et au plafond, et les deux buts
encastrés. Les collisions, les rayons des roues et le maillage affiché en dérivent tous ;
modifier l'arène revient à modifier cette fonction.

**Voiture.** Quatre rayons (un par roue) forment la suspension. Avec trois roues au contact,
la voiture est au sol : moteur, freinage, adhérence latérale, direction dépendante de la
vitesse, et une force qui la plaque aux murs. En l'air : contrôle du tangage, du lacet et du
tonneau avec amortissement, saut, double saut et flips. La carrosserie est une boîte dont les
huit coins sont testés contre l'arène.

**Ballon.** Sphère avec rebonds amortis, frottement qui convertit le glissement en rotation,
résistance au roulement et vitesse maximale.

**Frappe.** Le contact voiture-ballon combine un choc physique (masses), un frottement, et une
impulsion supplémentaire orientée depuis le centre de la voiture, dont la force dépend de la
vitesse relative.

## Réseau

Transport UDP, messages encodés avec `bincode` (`protocol.rs`), port 47800 par défaut.

1. Le client envoie `Hello` jusqu'à recevoir `Welcome`, qui lui attribue la voiture 1 ou 2.
2. À chaque pas, il envoie sa commande numérotée, accompagnée des trois précédentes pour
   résister aux pertes de paquets.
3. Le serveur range les commandes dans une file par joueur, en applique une par pas et envoie
   un instantané complet (environ 460 octets) un pas sur deux, avec le numéro de la dernière
   commande appliquée (`ack`).
4. Le client **prédit** : il simule sa propre voiture immédiatement. À chaque instantané, il
   repart de l'état du serveur et rejoue les commandes pas encore appliquées. L'écart visuel
   qui en résulte est résorbé en douceur.

Un client silencieux pendant 5 s est retiré ; le match repasse en attente d'un adversaire.
Un serveur muet pendant 3 s affiche « Connexion perdue » côté client.

## Rendu (`client`)

`wgpu` demande d'abord le backend **Vulkan** (MoltenVK sur macOS) et se rabat sur le backend
natif (Metal, DirectX 12) s'il est absent. Le backend choisi est affiché au lancement.

- Passe d'ombre : carte de profondeur 4096², lumière presque verticale.
- Passe principale en MSAA ×4 : arène (quadrillage et marquages calculés dans le shader),
  voitures, ballon et pastilles en maillages instanciés, puis particules additives et interface.
- Tous les maillages sont générés par le code (`meshes.rs`) ; l'arène est extraite du champ de
  distance par la méthode des *surface nets*. Il n'y a aucun fichier de ressources.
- L'interface (`hud.rs`, `menu.rs`) est dessinée avec des rectangles et une police matricielle
  5×7 intégrée.
