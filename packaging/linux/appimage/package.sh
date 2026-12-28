#!/bin/sh
# Construit Cracotte et l'empaquette dans
# target/package/cracotte-<version>-linux-<arch>.AppImage, pour l'architecture
# de cette machine. Ne demande que Docker.
#
#   packaging/linux/appimage/package.sh
#
# Dans un conteneur : le même fichier partout, qui tourne aussi sur des
# distributions plus anciennes que celle-ci (Dockerfile). Son cache est dans
# target/appimage.
set -eu

[ $# -eq 0 ] || { echo "Utilisation : $0" >&2; exit 2; }

packaging_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
root_dir=$(CDPATH= cd -- "$packaging_dir/../../.." && pwd)
command -v docker >/dev/null 2>&1 || { echo "Docker est nécessaire : introuvable." >&2; exit 1; }

image=cracotte-appimage
docker build -t "$image" "$packaging_dir"

# Créés ici : Docker les créerait au nom de root.
mkdir -p "$root_dir/target/appimage" "$root_dir/target/package"
# Pas de Git dans le conteneur : le commit et l'étiquette lui sont donnés
# (docs/versions.md).
commit=$(git -C "$root_dir" rev-parse --short=7 HEAD 2>/dev/null || true)
tag=${CRACOTTE_TAG:-$(git -C "$root_dir" describe --exact-match --tags --match='v*' HEAD 2>/dev/null || true)}
docker run --rm --user "$(id -u):$(id -g)" \
    -v "$root_dir:/src:ro" \
    -v "$root_dir/target/appimage:/build" \
    -v "$root_dir/target/package:/package" \
    -e CRACOTTE_COMMIT="$commit" -e CRACOTTE_TAG="$tag" \
    "$image" /src/packaging/linux/appimage/build.sh
