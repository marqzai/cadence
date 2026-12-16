Name:           cadence
Version:        %{?_version}%{!?_version:0.1.0}
Release:        1%{?dist}
Summary:        Local studio for kinetic captions and animated titles
License:        AGPL-3.0-or-later AND OFL-1.1
URL:            https://github.com/marqzdt/cadence

Requires:       glibc
Requires:       fontconfig
Requires:       libxkbcommon
Requires:       libxkbcommon-x11
Requires:       libX11
Requires:       libX11-xcb
Requires:       libXcursor
Requires:       libXi
Requires:       vulkan-loader
Recommends:     ffmpeg
Recommends:     mesa-vulkan-drivers

%global debug_package %{nil}

%description
Cadence is a 100% local desktop studio for creating kinetic captions and
animated dynamic titles, featuring 41 templates, local word-level transcription,
local AI Creative Direction, CLI (cadence-cli), MCP server (cadence-mcp),
and direct integration with FilmCraft, EffectCraft, and DaVinci Resolve.

%install
install -Dm755 %{_sourcedir}/cadence %{buildroot}%{_bindir}/cadence
install -Dm755 %{_sourcedir}/cadence-cli %{buildroot}%{_bindir}/cadence-cli
install -Dm755 %{_sourcedir}/cadence-mcp %{buildroot}%{_bindir}/cadence-mcp

install -Dm644 %{_sourcedir}/io.github.marqzdt.Cadence.desktop %{buildroot}%{_datadir}/applications/io.github.marqzdt.Cadence.desktop
install -Dm644 %{_sourcedir}/io.github.marqzdt.Cadence.metainfo.xml %{buildroot}%{_datadir}/metainfo/io.github.marqzdt.Cadence.metainfo.xml
install -Dm644 %{_sourcedir}/cadence-512.png %{buildroot}%{_datadir}/icons/hicolor/512x512/apps/io.github.marqzdt.Cadence.png
install -Dm644 %{_sourcedir}/cadence-256.png %{buildroot}%{_datadir}/icons/hicolor/256x256/apps/io.github.marqzdt.Cadence.png
install -Dm644 %{_sourcedir}/cadence-128.png %{buildroot}%{_datadir}/icons/hicolor/128x128/apps/io.github.marqzdt.Cadence.png
install -Dm644 %{_sourcedir}/cadence-64.png %{buildroot}%{_datadir}/icons/hicolor/64x64/apps/io.github.marqzdt.Cadence.png

install -Dm644 %{_sourcedir}/LICENSE %{buildroot}%{_licensedir}/%{name}/LICENSE
install -d %{buildroot}%{_licensedir}/%{name}/fonts
install -m644 %{_sourcedir}/fonts/*.txt %{_sourcedir}/fonts/README.md %{buildroot}%{_licensedir}/%{name}/fonts/

%files
%license %{_licensedir}/%{name}/LICENSE
%license %{_licensedir}/%{name}/fonts/
%{_bindir}/cadence
%{_bindir}/cadence-cli
%{_bindir}/cadence-mcp
%{_datadir}/applications/io.github.marqzdt.Cadence.desktop
%{_datadir}/metainfo/io.github.marqzdt.Cadence.metainfo.xml
%{_datadir}/icons/hicolor/512x512/apps/io.github.marqzdt.Cadence.png
%{_datadir}/icons/hicolor/256x256/apps/io.github.marqzdt.Cadence.png
%{_datadir}/icons/hicolor/128x128/apps/io.github.marqzdt.Cadence.png
%{_datadir}/icons/hicolor/64x64/apps/io.github.marqzdt.Cadence.png
