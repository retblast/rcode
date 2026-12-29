{
  description = "rcodE - native Wayland code editor built with Rust, GPUI, and Meniscus";
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs =
    { self, nixpkgs, ... }:
    let
      system = "x86_64-linux";
      pkgs = nixpkgs.legacyPackages.${system};
      inherit (pkgs) lib;
      libraries = with pkgs; [
        fontconfig
        freetype
        libdrm
        libgcc
        libx11
        libxcb
        libxkbcommon
        openssl
        vulkan-loader
        wayland
      ];
      tools = with pkgs; [
        clang
        cmake
        pkg-config
      ];
      fonts = pkgs.makeFontsConf {
        fontDirectories = with pkgs; [
          cantarell-fonts
          dejavu_fonts
          noto-fonts-cjk-sans
          noto-fonts-color-emoji
        ];
      };
    in
    {
      packages.${system}.default = pkgs.callPackage ./default.nix { };
      overlays.default = final: prev: {
        rcode = final.callPackage ./default.nix { };
      };
      devShells.${system}.default = pkgs.mkShell {
        strictDeps = true;
        packages =
          tools
          ++ (with pkgs; [
            cargo
            rustc
            rustfmt
            clippy
            rust-analyzer
            dbus
            git
            fontconfig.bin
            xvfb-run
            sccache
            mold
          ]);
        buildInputs = libraries;
        LD_LIBRARY_PATH = lib.makeLibraryPath libraries;
        FONTCONFIG_FILE = fonts;
      };
    };
}
