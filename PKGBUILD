# Maintainer: satori-5423 <develop@satori-5423.com>
# Contributor: satori-5423 <develop@satori-5423.com>

pkgname=woman
pkgver=0.3.0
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
makedepends=('cargo')
source=("$pkgname-$pkgver.tar.gz::https://github.com/satori-5423/woman/archive/v$pkgver.tar.gz")
sha256sums=('cc9e8a5cb7f65b7ead377061700cc1a4055e89ee980d4807ce78e54dd134b4b6')

build() {
    cd "$srcdir/$pkgname-$pkgver"
    # Strip -flto=auto from CFLAGS to avoid GCC LTO ↔ LLD linker incompatibility.
    # ring's C/assembly code compiled with GCC LTO produces objects that lld
    # (LLVM linker) cannot read, causing undefined reference errors.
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
