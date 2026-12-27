# Maintainer: satori-5423 <develop@satori-5423.com>
# Contributor: satori-5423 <develop@satori-5423.com>

pkgname=woman
pkgver=0.3.1
pkgrel=1
pkgdesc='AI-Powered Man Page Translation Tool'
arch=('x86_64')
url='https://github.com/satori-5423/woman'
license=('MIT')
depends=(
    'man-db'
    'glibc'
    'gcc-libs'
    'libsecret'
)
optdepends=(
    'opencode: OpenCode CLI provider and OpenCode Go CLI credential fallback'
)
makedepends=('cargo' 'cmake')
source=("$pkgname-$pkgver.tar.gz::https://github.com/satori-5423/woman/archive/v$pkgver.tar.gz")
sha256sums=('a5d04fb400a6f34624f8312aee7ade3d35dc41cac0eb15ffd3d4175b48ff0e27')

build() {
    cd "$srcdir/$pkgname-$pkgver"
    # Strip -flto=auto from CFLAGS to avoid GCC LTO ↔ LLD linker incompatibility
    # with native C/assembly crypto objects.
    export CFLAGS="${CFLAGS/-flto=auto/}"
    cargo build --release --locked
}

check() {
    cd "$srcdir/$pkgname-$pkgver"
    cargo test --release --locked
}

package() {
    cd "$srcdir/$pkgname-$pkgver"

    # Binary
    install -Dm755 "target/release/$pkgname" "$pkgdir/usr/bin/$pkgname"

    # Shell completions
    install -Dm644 completions/woman.fish "$pkgdir/usr/share/fish/vendor_completions.d/woman.fish"

    # License
    install -Dm644 LICENSE "$pkgdir/usr/share/licenses/$pkgname/LICENSE"
}
