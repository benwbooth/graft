# netmuxd: a usbmuxd that also finds iPhones on Wi-Fi (Bonjour
# _apple-mobdev2._tcp). graft runs it in front of the system usbmuxd
# (--upstream-usbmuxd), so xtool and libimobiledevice see the phone over
# USB or Wi-Fi through one socket. Not in nixpkgs.
{ lib, rustPlatform, fetchFromGitHub, pkg-config, cmake, perl, go, aws-lc ? null }:

rustPlatform.buildRustPackage rec {
  pname = "netmuxd";
  version = "0.4.4";
  src = fetchFromGitHub {
    owner = "jkcoxson";
    repo = "netmuxd";
    rev = "v${version}";
    hash = "sha256-ExoeO0RPCogqGqGzLMnq2cZT0t6qnuLIis7ewKHt/DI=";
  };
  cargoHash = "sha256-m4sqIM5vv8fy1ezRh8TQr6qsPdLrtNMgNKCJMqr7C70=";
  # aws-lc-sys builds its C library with cmake.
  nativeBuildInputs = [ pkg-config cmake perl go ];
  dontUseCmakeConfigure = true;
  # NixOS 26.11's cargo hook sets AWS_LC_SYS_USE_SYSTEM: aws-lc-sys then
  # needs nixpkgs' aws-lc instead of building its own (harmless on 26.05).
  buildInputs = lib.optional (aws-lc != null) aws-lc;
  doCheck = false;
  meta = {
    description = "usbmuxd replacement that also connects to iOS devices over the network";
    homepage = "https://github.com/jkcoxson/netmuxd";
    license = lib.licenses.lgpl21Only;
    mainProgram = "netmuxd";
  };
}
