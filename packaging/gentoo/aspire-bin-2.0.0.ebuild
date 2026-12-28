# Aspire Shell from the release's ready binaries (tools/dist.sh). From source: ./install.sh on Gentoo.
EAPI=8

inherit xdg

DESCRIPTION="Lightweight pixel-art desktop shell for Wayland (MangoWM, sway, wlroots)"
HOMEPAGE="https://github.com/zxvsho/Aspire"
SRC_URI="https://github.com/zxvsho/Aspire/releases/download/v${PV}/aspire-${PV}-x86_64-linux.tar.gz"
S="${WORKDIR}/aspire-${PV}-x86_64-linux"

LICENSE="MIT OFL-1.1"
SLOT="0"
KEYWORDS="~amd64"
IUSE="+files +view +play +shot +loom"
RESTRICT="strip"
QA_PREBUILT="usr/bin/*"

RDEPEND="
	sys-libs/pam
	sys-auth/polkit
	x11-libs/libxkbcommon
	loom? ( media-libs/fontconfig )
	play? ( media-video/mpv )
	shot? ( gui-apps/grim )
"

src_install() {
	local p
	./stage.sh --prefix /usr --destdir "${D}" --managed --only aspire-shell || die
	for p in files view play shot; do
		use "${p}" && { ./stage.sh --prefix /usr --destdir "${D}" --managed --only "aspire-${p}" || die; }
	done
	use loom && { ./stage.sh --prefix /usr --destdir "${D}" --managed --only loom || die; }
}
