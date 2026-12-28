#!/bin/sh
# Seconde moitié de package.sh, dans le conteneur : /src est le dépôt (lecture
# seule), /build le cache, /package la sortie.
set -eu

export HOME=/build CARGO_HOME=/build/cargo CARGO_TARGET_DIR=/build/target
cd /src
cargo build --release --locked
version=$(cargo pkgid --locked | sed 's/.*[#@]//')
arch=$(uname -m)

app=/build/AppDir
rm -rf "$app"
install -Dm755 -s "$CARGO_TARGET_DIR/release/cracotte" "$app/usr/bin/cracotte"
install -Dm755 packaging/linux/appimage/AppRun "$app/AppRun"
install -Dm644 assets/icons/app.svg "$app/usr/share/icons/hicolor/scalable/apps/cracotte.svg"
install -Dm644 assets/icons/document.svg \
    "$app/usr/share/icons/hicolor/scalable/mimetypes/application-x-cracotte.svg"
install -Dm644 packaging/linux/cracotte.metainfo.xml \
    "$app/usr/share/metainfo/cracotte.metainfo.xml"
install -Dm644 packaging/linux/cracotte-mime.xml "$app/usr/share/mime/packages/cracotte.xml"
# Sans TryExec : le programme n'est pas dans le PATH, le bureau cacherait le
# lanceur.
mkdir -p "$app/usr/share/applications"
sed -e '/^#/d' -e '/^TryExec=/d' -e "\$aX-AppImage-Version=$version" \
    packaging/linux/cracotte.desktop >"$app/usr/share/applications/cracotte.desktop"
# Ce que cherchent à la racine les gestionnaires de fichiers et les outils.
ln -s usr/share/applications/cracotte.desktop "$app/cracotte.desktop"
ln -s usr/share/icons/hicolor/scalable/apps/cracotte.svg "$app/cracotte.svg"
ln -s cracotte.svg "$app/.DirIcon"
install -Dm644 LICENSE.md "$app/usr/share/licenses/cracotte/LICENSE.md"
python3 packaging/notices.py "$app/usr/share/licenses/cracotte"

licenses=/src/packaging/linux/appimage/licenses

# licences PAQUET : copie les licences d'un paquet d'AlmaLinux, et arrête tout
# s'il n'y en a pas. Certains laissent la leur à un autre paquet des mêmes
# sources, ou la rangent dans la documentation. libxcb n'en a aucune : son
# texte vient de ses sources.
licences() {
    dest="$app/usr/share/licenses/$1"
    case "$1" in
        libxkbcommon-x11) from=libxkbcommon ;;
        libX11-xcb) from=libX11-common ;;
        *) from=$1 ;;
    esac
    if [ -d "$licenses/$1" ]; then
        files=$(ls -d "$licenses/$1"/*)
    else
        files=$(rpm -q --licensefiles "$from")
        [ -n "$files" ] || files=$(rpm -q --docfiles "$from" | grep -E '/(COPYING|LICEN[CS]E)[^/]*$') || true
    fi
    found=
    for file in $files; do
        [ -f "$file" ] || continue
        install -Dm644 "$file" "$dest/${file##*/}"
        found=1
    done
    [ -n "$found" ] || { echo "Pas de licence pour le paquet $1 : voir licences dans $0" >&2; exit 1; }
}

# fallback GROUPE BIBLIOTHÈQUE... : ne servent que si le système n'a pas l'une
# du groupe (AppRun). Les pilotes OpenGL, libX11, libxcb et libwayland-client
# sont toujours ceux du système.
fallback() {
    dir="$app/usr/lib/fallback/$1"
    shift
    mkdir -p "$dir"
    for lib in "$@"; do
        install -m755 "/usr/lib64/$lib" "$dir/"
        package=$(rpm -qf --qf '%{NAME}' "/usr/lib64/$lib")
        licences "$package"
    done
}
# Ensemble : libxkbcommon-x11 dépend de l'intérieur du libxkbcommon de sa
# version.
fallback xkbcommon libxkbcommon.so.0 libxkbcommon-x11.so.0 libxcb-xkb.so.1
fallback x11-xcb libX11-xcb.so.1
fallback xcursor libXcursor.so.1
fallback xi libXi.so.6
fallback xrender libXrender.so.1
fallback xfixes libXfixes.so.3
fallback wayland-egl libwayland-egl.so.1

# Le moteur est statique : il contient d'autres projets. Sa version est dans le
# nom du dossier : une nouvelle arrête tout tant que ses licences n'y sont pas.
runtime_licenses="$licenses/runtime-$(cat /opt/appimage-runtime.version)"
[ -d "$runtime_licenses" ] || { echo "Pas de licences pour ce moteur d'AppImage : $runtime_licenses" >&2; exit 1; }
install -Dm644 -t "$app/usr/share/licenses/appimage-runtime" "$runtime_licenses"/*

# Une AppImage est le moteur suivi d'une image squashfs du dossier. Son nom est
# celui que cherche la mise à jour (src/app/update/install.rs) : le changer
# empêcherait les versions déjà installées de se mettre à jour.
output="/package/cracotte-$version-linux-$arch.AppImage"
rm -f /build/app.squashfs
mksquashfs "$app" /build/app.squashfs -root-owned -noappend -comp zstd -no-progress -quiet
cat /opt/appimage-runtime /build/app.squashfs >"$output.part"
chmod 755 "$output.part"
mv -f "$output.part" "$output"
rm /build/app.squashfs
# Le paquet démarre, et sait quelle version il est.
"$output" --appimage-extract-and-run --version
echo "Paquet : target/package/${output##*/}"
