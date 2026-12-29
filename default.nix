{ lib, rustPlatform, clang, cmake, pkg-config, fontconfig, freetype, libdrm, libgcc, libx11, libxcb, libxkbcommon, openssl, vulkan-loader, wayland, ... }:
let
  cargoToml = lib.importTOML ./Cargo.toml;
  version = cargoToml.package.version;
in
rustPlatform.buildRustPackage rec {
  pname = "rcode";
  inherit version;
  src = ./.;
  cargoLock.lockFile = ./Cargo.lock;
  cargoLock.allowBuiltinFetchGit = true;
  # rustPlatform supplies rustc/cargo (via its rustc wrapper).
  nativeBuildInputs = [ clang cmake pkg-config ];
  buildInputs = [ fontconfig freetype libdrm libgcc libx11 libxcb libxkbcommon openssl vulkan-loader wayland ];
  doCheck = false;
  meta = with lib; {
    description = "rcodE - native Wayland code editor built with Rust, GPUI, and Meniscus";
    license = licenses.mit;
    platforms = [ "x86_64-linux" ];
  };
}
