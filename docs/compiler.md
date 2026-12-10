# Compiler et publier

## Prérequis

- Rust 1.98 (fixé par `rust-toolchain.toml`, installé automatiquement par `rustup`).
- Linux : `pkg-config` et `libudev-dev` (manettes), une carte compatible Vulkan.
- macOS : rien d'obligatoire. Pour le rendu Vulkan, installer MoltenVK
  (`brew install molten-vk vulkan-loader`) ; sinon le jeu utilise Metal.
- Windows : les outils de compilation C++ de Visual Studio.

## Lancer

```bash
cargo run --release -p epicube-sport-arena
cargo run --release -p epicube-sport-arena-server -- --port 47800
```

Options du jeu :

| Option | Effet |
|---|---|
| (aucune) | écran titre |
| `--offline` | match contre le bot |
| `--freeplay` | jeu libre |
| `--host` | héberge une partie |
| `--connect IP[:PORT]` | rejoint un serveur |
| `--no-ballcam` | démarre sans la caméra ballon |
| `--autopilot` | le bot conduit votre voiture (essais) |
| `--shot F.png --shot-ticks N` | enregistre une image après N pas, puis quitte |
| `--version` | affiche la version |

## Tests

```bash
cargo test --workspace
```

Les tests de `shared/tests/physics.rs` vérifient sans fenêtre : repos sur la suspension,
vitesses maximales, virage, hauteurs de saut et de double saut, flip, montée au mur, rebonds
du ballon, frappe et but, pastilles, deux minutes de match entre bots, taille d'un instantané.

## Empaqueter

```bash
sh scripts/empaqueter.sh        # macOS, Linux
./scripts/empaqueter.ps1        # Windows
```

Résultat dans `dist/` : `epicube-sport-arena-<système>-<processeur>.tar.gz` (ou `.zip` sous
Windows), contenant le jeu, le serveur dédié et un `LISEZ-MOI.txt`.

## Publier une version

1. Changer `version` dans `[workspace.package]` du `Cargo.toml` racine.
2. Committer, puis pousser une étiquette :

   ```bash
   git tag v0.2.0 && git push origin v0.2.0
   ```

3. Le workflow `.github/workflows/build.yml` compile et teste sur macOS (arm64 et x86_64),
   Linux et Windows, puis joint les quatre archives à la release de l'étiquette.
4. Compléter les notes de la release sur GitHub.

L'Epicube Hub suit les releases du dépôt : une nouvelle release publiée est proposée
automatiquement aux joueurs. Le fichier `epicube-sport-arena.cfg` est conservé lors des mises
à jour.
