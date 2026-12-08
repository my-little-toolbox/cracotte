#!/bin/sh
# Installe (ou désinstalle) Cracotte : programme, lanceur .desktop, icône,
# métadonnées AppStream et type MIME des documents .crac, selon les
# emplacements freedesktop. Comme packaging/linux/install.sh de Wasabi.
#
#   packaging/linux/install.sh                    # dans ~/.local (sans sudo)
#   sudo packaging/linux/install.sh               # dans /usr/local
#   packaging/linux/install.sh --prefix /opt/cracotte
#   packaging/linux/install.sh --uninstall        # retire ces fichiers, et eux seuls
#
# DESTDIR (variable d'environnement) est respecté, pour les créateurs de paquets.
set -eu

usage() {
    cat <<'USAGE'
Utilisation : install.sh [--prefix DOSSIER] [--no-build] [--uninstall]

  --prefix DOSSIER  emplacement d'installation
                    (défaut : ~/.local, ou /usr/local en root)
  --no-build        ne pas compiler : utiliser target/release/cracotte existant
  --uninstall       retirer les fichiers installés par ce script
USAGE
}

root_dir=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
packaging_dir="$root_dir/packaging/linux"

if [ "$(id -u)" -eq 0 ]; then
    prefix=/usr/local
    # Compiler en root laisserait dans target/ des fichiers appartenant à root.
    build=no
else
    prefix="$HOME/.local"
    build=yes
fi
action=install

while [ $# -gt 0 ]; do
    case "$1" in
        --prefix)
            [ $# -ge 2 ] || { usage >&2; exit 2; }
            prefix=$2
            shift 2
            ;;
        --prefix=*)
            prefix=${1#--prefix=}
            shift
            ;;
        --no-build) build=no; shift ;;
        --uninstall) action=uninstall; shift ;;
        -h | --help) usage; exit 0 ;;
        *) usage >&2; exit 2 ;;
    esac
done

case "$prefix" in
    /*) ;;
    *) echo "Le préfixe doit être un chemin absolu : $prefix" >&2; exit 2 ;;
esac
# Ces caractères demanderaient un échappement dans le .desktop et dans sed
# (`%` introduit un code de champ dans Exec=).
case "$prefix" in
    *[\"\`\$\\\|\&%]*)
        echo "Caractère non pris en charge dans le préfixe : $prefix" >&2
        exit 2
        ;;
esac

destdir=${DESTDIR:-}
bin_file="$prefix/bin/cracotte"
data_dir="$prefix/share"
desktop_file="$data_dir/applications/cracotte.desktop"
icon_file="$data_dir/icons/hicolor/scalable/apps/cracotte.svg"
metainfo_file="$data_dir/metainfo/cracotte.metainfo.xml"
mime_file="$data_dir/mime/packages/cracotte.xml"
# Icône des documents .crac : facultative (voir cracotte-mime.xml).
document_icon="$root_dir/assets/icons/document.svg"
document_icon_file="$data_dir/icons/hicolor/scalable/mimetypes/application-x-cracotte.svg"

# Prévient le bureau des changements ; sans ces outils, il les verra plus tard.
refresh_caches() {
    [ -z "$destdir" ] || return 0
    # Base des types MIME : sans elle, les .crac ne sont pas reconnus.
    if command -v update-mime-database >/dev/null 2>&1; then
        update-mime-database "$data_dir/mime" >/dev/null 2>&1 || true
    fi
    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database -q "$data_dir/applications" 2>/dev/null || true
    fi
    # Un icon-theme.cache existant (souvent laissé par une autre application
    # dans ~/.local, sans index.theme) masque toute icône qu'il ne connaît pas :
    # il faut le régénérer. Sans cache ni index.theme, il n'y a rien à faire.
    hicolor="$data_dir/icons/hicolor"
    if [ -f "$hicolor/icon-theme.cache" ] || [ -f "$hicolor/index.theme" ]; then
        if command -v gtk-update-icon-cache >/dev/null 2>&1; then
            gtk-update-icon-cache -q -f -t "$hicolor" 2>/dev/null || true
        fi
        # GTK juge le cache à jour d'après la date du dossier du thème.
        touch "$hicolor" 2>/dev/null || true
    fi
}

if [ "$action" = uninstall ]; then
    for file in "$bin_file" "$desktop_file" "$icon_file" "$metainfo_file" \
        "$mime_file" "$document_icon_file"; do
        if [ -e "$destdir$file" ]; then
            rm -f -- "$destdir$file"
            echo "Retiré : $destdir$file"
        fi
    done
    refresh_caches
    echo "Cracotte est désinstallé de $prefix (les préférences et les thèmes sont conservés)."
    exit 0
fi

binary="$root_dir/target/release/cracotte"
if [ "$build" = yes ]; then
    echo "Compilation (cargo build --release --locked)…"
    (cd "$root_dir" && cargo build --release --locked)
fi
if [ ! -x "$binary" ]; then
    echo "Programme introuvable : $binary" >&2
    echo "Compilez d'abord, sans sudo : cargo build --release --locked" >&2
    exit 1
fi

install -Dm755 "$binary" "$destdir$bin_file"
install -Dm644 "$root_dir/assets/icons/app.svg" "$destdir$icon_file"
install -Dm644 "$packaging_dir/cracotte.metainfo.xml" "$destdir$metainfo_file"
install -Dm644 "$packaging_dir/cracotte-mime.xml" "$destdir$mime_file"
if [ -f "$document_icon" ]; then
    install -Dm644 "$document_icon" "$destdir$document_icon_file"
fi

# Chemin complet dans le lanceur : ~/.local/bin n'est pas toujours dans le PATH
# de la session graphique.
mkdir -p "$destdir$data_dir/applications"
sed -e "s|^TryExec=.*|TryExec=$bin_file|" \
    -e "s|^Exec=cracotte |Exec=\"$bin_file\" |" \
    "$packaging_dir/cracotte.desktop" >"$destdir$desktop_file"
chmod 644 "$destdir$desktop_file"

refresh_caches

echo "Cracotte est installé :"
echo "  $destdir$bin_file"
echo "  $destdir$desktop_file"
echo "  $destdir$icon_file"
echo "  $destdir$metainfo_file"
echo "  $destdir$mime_file (documents .crac)"
if [ -f "$document_icon" ]; then
    echo "  $destdir$document_icon_file"
fi
