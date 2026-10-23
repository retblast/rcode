{
	description = "rcodE - a GTK4 + Rust code editor";

	inputs.nixpkgs.url = "nixpkgs/nixos-unstable";

	outputs =
		{ self, nixpkgs }:
		let
			system = "x86_64-linux";
			pkgs = nixpkgs.legacyPackages.${system};
		in
		{
			devShells.${system}.default = pkgs.mkShell {
				packages = with pkgs; [
					rustc
					cargo
					clippy
					rust-analyzer
					gcc
					pkg-config
					# Runtime dependency of the git status provider.
					git
					(python3.withPackages (ps: [ ps.pillow ]))
					glib
					# SVG loader for gdk-pixbuf. Without it, the design icons
					# fail to load silently in the dev shell.
					librsvg
					gtk4
					gtksourceview5
					blueprint-compiler
					# UI verification: headless display, synthetic input,
					# screenshots and pixel analysis.
					xvfb-run
					xdotool
					imagemagick
				];

				RUST_SRC_PATH = toString pkgs.rustPlatform.rustLibSrc;

				shellHook = ''
					mkdir -p data/schemas
					glib-compile-schemas --strict --targetdir=data/schemas data/
					export GSETTINGS_SCHEMA_DIR="$PWD/data/schemas''${GSETTINGS_SCHEMA_DIR:+:$GSETTINGS_SCHEMA_DIR}"
				'';
			};
		};
}
