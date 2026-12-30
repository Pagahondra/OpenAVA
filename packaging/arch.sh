#!/usr/bin/env bash
# Makes the Arch Linux package from the archive linux.sh wrote, for any processor:
#
#   packaging/arch.sh dist/openava-<version>-linux-<arch>.tar.gz
#
# Needs makepkg, so Arch Linux or its container, and an ordinary user: makepkg refuses to run as root.
archive=$(realpath "${1:?usage: packaging/arch.sh <archive>}")
. "$(dirname "$0")/env.sh"
name=$(basename "$archive" .tar.gz)
arch=${name##*-}

# Without the libraries of X11 there would be no window outside Wayland, and pacman does not install optional ones.
cat > "$WORK/PKGBUILD" <<END
pkgname=openava
pkgver=${VERSION//-/_}
pkgrel=1
pkgdesc='$SUMMARY'
arch=('$arch')
url='$HOMEPAGE'
license=('MIT OR Apache-2.0')
depends=('gcc-libs' 'glibc' 'hicolor-icon-theme' 'libglvnd' 'libx11' 'libxcursor' 'libxi' 'libxkbcommon'
         'libxkbcommon-x11' 'vulkan-icd-loader')
optdepends=('xdg-desktop-portal: file dialogs' 'mesa: OpenGL')
options=('!strip' '!debug')
package() {
    mkdir -p "\$pkgdir/usr/share/licenses"
    tar -xzf '$archive' -C "\$pkgdir/usr" --strip-components=1
    cp -R "\$pkgdir/usr/share/doc/openava" "\$pkgdir/usr/share/licenses/openava"
}
END
cd "$WORK" || exit
CARCH=$arch PKGEXT=.pkg.tar.zst PKGDEST=$WORK makepkg --nodeps --force
mv "$WORK"/openava-*.pkg.tar.zst "$DIST/$name.pkg.tar.zst"
