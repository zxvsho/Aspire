# Aspire Shell from the release's ready binaries (tools/dist.sh), one subpackage per program.
# rpmbuild -bb packaging/fedora/aspire.spec, the archive in ~/rpmbuild/SOURCES
%global debug_package %{nil}
%global __brp_strip %{nil}

Name:           aspire
Version:        2.0.0
Release:        1%{?dist}
Summary:        Lightweight pixel-art desktop shell for Wayland (MangoWM, sway, wlroots)
License:        MIT
URL:            https://github.com/zxvsho/Aspire
Source0:        https://github.com/zxvsho/Aspire/releases/download/v%{version}/aspire-%{version}-x86_64-linux.tar.gz
ExclusiveArch:  x86_64

%description
The Aspire Shell for Wayland (MangoWM, sway, wlroots) and its app modules, each its own package.

%package shell
Summary:        Bar, launcher, dock, lock screen, notifications and widgets for Wayland compositors
Requires:       pam polkit libxkbcommon
Recommends:     (mango or sway)
Recommends:     aspire-files aspire-view aspire-play aspire-shot aspire-loom xdg-desktop-portal-wlr udisks2 gvfs grim wl-clipboard cliphist playerctl brightnessctl
%description shell
The Aspire Shell: a pixel-art desktop shell for MangoWM, sway and other wlroots compositors.

%package files
Summary:        File manager and the file dialog of every app
Requires:       libxkbcommon
Recommends:     ffmpegthumbnailer bsdtar udisks2 gvfs
%description files
aspire-files.

%package view
Summary:        Image viewer with quick edits
Requires:       libxkbcommon
%description view
aspire-view.

%package play
Summary:        Video and music player
Requires:       mpv-libs libxkbcommon
%description play
aspire-play.

%package shot
Summary:        Screenshots, marks, text and QR
Requires:       grim libxkbcommon
Recommends:     tesseract zbar
%description shot
aspire-shot.

%package loom
Summary:        LOOM color theme editor
Requires:       fontconfig
%description loom
LOOM, Aspire's color theme editor.

%prep
%setup -q -n aspire-%{version}-x86_64-linux

%install
./stage.sh --prefix %{_prefix} --destdir %{buildroot} --managed

%files shell
%{_bindir}/aspire
%{_bindir}/aspire-shell
%{_bindir}/aspire-agents
%config(noreplace) %{_sysconfdir}/xdg/autostart/aspire-shell.desktop
%{_datadir}/fontconfig/conf.avail/50-aspire-pixel.conf
%{_datadir}/fonts/aspire-shell
%{_datadir}/aspire-shell
%{_datadir}/licenses/aspire-shell

%files files
%{_bindir}/aspire-files
%{_datadir}/applications/aspire-files.desktop
%{_datadir}/xdg-desktop-portal/portals/aspire.portal
%{_datadir}/dbus-1/services/org.freedesktop.impl.portal.desktop.aspire.service
%{_datadir}/licenses/aspire-files

%files view
%{_bindir}/aspire-view
%{_datadir}/applications/aspire-view.desktop
%{_datadir}/licenses/aspire-view

%files play
%{_bindir}/aspire-play
%{_datadir}/applications/aspire-play.desktop
%{_datadir}/licenses/aspire-play

%files shot
%{_bindir}/aspire-shot
%{_datadir}/licenses/aspire-shot

%files loom
%{_bindir}/loom
%{_bindir}/loom-gui
%{_datadir}/applications/loom.desktop
%{_datadir}/icons/hicolor/scalable/apps/loom.svg
%{_datadir}/icons/hicolor/symbolic/apps/loom-symbolic.svg
%{_datadir}/licenses/loom
