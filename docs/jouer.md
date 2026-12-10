# Jouer

## Modes

| Mode | Description |
|---|---|
| Jouer contre le bot | Match complet contre l'ordinateur. Vous êtes l'équipe bleue. |
| Jeu libre | Seul sur le terrain, sans chrono : pour travailler les sauts, flips et aériens. |
| Héberger une partie | Le jeu lance un serveur sur le port UDP 47800 et vous y connecte. L'adresse à donner à l'adversaire s'affiche en haut de l'écran tant qu'il n'est pas arrivé. |
| Rejoindre une partie | Saisissez l'adresse de l'hôte, avec ou sans port (`192.168.1.20` ou `192.168.1.20:47800`). La dernière adresse est retenue dans `epicube-sport-arena.cfg`. |

**Échap** (ou **Start** à la manette) ramène à l'écran titre. Quitter une partie hébergée
arrête son serveur.

## Commandes

| Action | Clavier / souris | Manette |
|---|---|---|
| Accélérer / reculer | W / S (ou flèches) | gâchette droite / gauche |
| Tourner (au sol), lacet (en l'air) | A / D (ou flèches) | stick gauche |
| Tangage en l'air | W / S | stick gauche haut / bas |
| Sauter | Espace ou clic droit | A |
| Boost | Maj gauche ou clic gauche | B |
| Dérapage ; en l'air, A/D font le tonneau | Ctrl gauche ou C | X |
| Tonneau | Q / E | LB / RB |
| Caméra ballon | F ou Tab | Y |
| Menu | Échap | Start |

## Mécaniques

**Conduite.** La voiture accélère jusqu'à 1 410 de vitesse au moteur et 2 300 avec le boost.
Plus elle va vite, plus son rayon de braquage s'élargit. Le dérapage réduit l'adhérence
latérale pour pivoter sur place.

**Murs et plafond.** Les transitions sont courbes : en roulant vers un mur, la voiture y monte
et y reste collée tant que ses roues touchent.

**Saut.** Maintenir le saut pendant 0,2 s fait monter plus haut. Un second appui en l'air,
dans les 1,25 s qui suivent, donne :
- sans direction, un **double saut** ;
- avec une direction, un **flip** : avant, arrière, latéral ou diagonal, qui pousse la
  voiture dans cette direction et la fait tourner sur elle-même.

Le flip est rendu à l'atterrissage sur les quatre roues.

**En l'air.** Tangage, lacet et tonneau se contrôlent librement. Le boost pousse vers l'avant
de la voiture : orienter le nez vers le haut permet de voler (aérien).

**Boost.** La jauge démarre à 33 et se vide en 3 s de poussée continue. Elle se recharge sur
les pastilles :
- 6 grosses pastilles (coins et milieux des côtés) : remplissent la jauge, réapparaissent en 10 s ;
- 24 petites pastilles : +12, réapparaissent en 4 s.

**Supersonique.** Au-delà de 2 200 de vitesse, une traînée apparaît. Percuter l'adversaire en
étant supersonique le **démolit** : il réapparaît dans son camp au bout de 3 s.

**Ballon.** Il rebondit sur toutes les surfaces, prend de l'effet et roule. La force d'une
frappe dépend de la vitesse de l'impact ; la direction, du point de contact avec la voiture.
L'ombre du ballon, presque à la verticale, indique où il va retomber. Quand il sort de l'écran,
un repère sur le bord indique sa direction.

**Caméra ballon.** Activée par défaut, elle garde le ballon dans le champ. Désactivée, la
caméra suit l'avant de la voiture.

## Règles du match

- Engagement avec un compte à rebours de 3 s, depuis une des cinq positions de départ, tirée
  au hasard et symétrique pour les deux joueurs.
- Match de 5 minutes. À 0:00, le jeu continue jusqu'à ce que le ballon touche le sol.
- Un but est marqué quand le ballon a entièrement franchi la ligne. L'explosion repousse les
  voitures proches, puis un nouvel engagement a lieu.
- En cas d'égalité : **prolongation** en but en or, le premier but gagne.
- Après l'écran de victoire, un nouveau match commence avec les mêmes joueurs.
