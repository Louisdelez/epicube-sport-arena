#!/bin/sh
# Compile Epicube Sport Arena et rassemble une version prête à distribuer (macOS ou Linux).
# Résultat : dist/epicube-sport-arena-<système>-<processeur>/ et l'archive .tar.gz du même nom.
#
# Linux : il faut pkg-config et les en-têtes de libudev (manettes), par exemple
#   Debian / Ubuntu : sudo apt install build-essential pkg-config libudev-dev
#   Fedora          : sudo dnf install gcc pkgconf-pkg-config systemd-devel
#   Arch            : sudo pacman -S base-devel
set -eu
cd "$(dirname "$0")/.."

case "$(uname -s)" in
    Darwin) os=macos ;;
    Linux) os=linux ;;
    *) echo "Système non pris en charge par ce script : $(uname -s)" >&2; exit 1 ;;
esac
name="epicube-sport-arena-$os-$(uname -m)"
out="dist/$name"

cargo build --release -p epicube-sport-arena -p epicube-sport-arena-server

rm -rf "$out"
mkdir -p "$out"
cp target/release/epicube-sport-arena target/release/epicube-sport-arena-server "$out/"
cp LICENSE "$out/LICENSE.txt"
cat > "$out/LISEZ-MOI.txt" <<LISEZ
Epicube Sport Arena

Lancer le jeu : double-cliquer sur epicube-sport-arena, ou dans un terminal :
    ./epicube-sport-arena

L'écran titre propose un match contre le bot, le jeu libre, et les parties en réseau
(héberger ou rejoindre). Les parties en réseau utilisent le port UDP 47800.

Serveur dédié (facultatif) :
    ./epicube-sport-arena-server --port 47800

Linux : il faut une carte graphique compatible Vulkan.
macOS : au premier lancement, clic droit sur epicube-sport-arena puis « Ouvrir », car
l'exécutable n'est pas signé. Le rendu utilise Vulkan si MoltenVK est installé, Metal sinon.
LISEZ

tar -czf "dist/$name.tar.gz" -C dist "$name"
echo "Prêt : $out et dist/$name.tar.gz"
