# SongNotes drummachine from the GitHub release tarball (prebuilt, no Rust), patched for Nix.
# `desktop = true` keeps the desktop entry and icons; `false` is the standalone form with only bin/drummachine.
{ lib, stdenv, fetchurl, autoPatchelfHook, makeWrapper, ffmpeg-headless
, libxkbcommon, libxcb, libX11, wayland, vulkan-loader, fontconfig, freetype, zlib, alsa-lib, pipewire, desktop ? true }:

let
  release = lib.importJSON ./release.json;
  src = release.${stdenv.hostPlatform.system} or (throw "drummachine: no release for ${stdenv.hostPlatform.system}");
in
stdenv.mkDerivation {
  pname = if desktop then "drummachine" else "drummachine-standalone";
  inherit (release) version;

  src = fetchurl { inherit (src) url sha256; };

  nativeBuildInputs = [ autoPatchelfHook makeWrapper ];
  buildInputs = [ libxkbcommon libxcb libX11 wayland fontconfig freetype zlib alsa-lib pipewire stdenv.cc.cc.lib ];

  dontConfigure = true;
  dontBuild = true;

  installPhase = ''
    runHook preInstall
    install -Dm755 bin/drummachine $out/bin/drummachine
    install -Dm644 LICENSE $out/share/licenses/drummachine/LICENSE
  '' + lib.optionalString desktop ''
    cp -a share/applications share/icons share/mime $out/share/
  '' + ''
    runHook postInstall
  '';

  # GPUI loads Vulkan, Wayland and xkbcommon at run time (dlopen).
  postFixup = ''
    wrapProgram $out/bin/drummachine --prefix LD_LIBRARY_PATH : ${lib.makeLibraryPath [ vulkan-loader wayland libxkbcommon libX11 libxcb ]} \
      --suffix PATH : ${lib.makeBinPath [ ffmpeg-headless ]}
  '';

  meta = {
    description = "Play, record and layer drum patterns with the keyboard, desktop app";
    homepage = "https://songnotes.weirdbrains.com";
    license = lib.licenses.bsd3;
    platforms = [ "x86_64-linux" ];
    mainProgram = "drummachine";
    sourceProvenance = [ lib.sourceTypes.binaryNativeCode ];
  };
}
