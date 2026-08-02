{
  description = "Castle Adventure — a from-scratch Rust port of the 1984 DOS game";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    flake-utils.url = "github:numtide/flake-utils";
  };

  outputs = inputs@{ self, nixpkgs, flake-utils }:
    flake-utils.lib.eachDefaultSystem (system:
      let
        pkgs = import nixpkgs { inherit system; };

        # Runtime/link libraries provided from nixpkgs (decoupled from the host):
        #   alsa-lib  — audio (rodio -> cpal -> ALSA -> PipeWire)
        #   SDL2      — the graphical "DOS view" (--dos), rendered with a bitmap font
        libs = with pkgs; [ alsa-lib SDL2 ];

        castle-adventure = pkgs.rustPlatform.buildRustPackage {
          pname = "castle-adventure";
          version = "0.1.0";
          src = ./.;
          cargoLock.lockFile = ./Cargo.lock;
          nativeBuildInputs = [ pkgs.pkg-config ];
          buildInputs = libs;
          # The game loads assets/*.txt relative to the binary; ship them.
          postInstall = ''
            mkdir -p $out/share/castle-adventure
            cp -r $src/assets $out/share/castle-adventure/
          '';
        };
      in {
        packages.default = castle-adventure;

        devShells.default = pkgs.mkShell {
          FLAKE_INPUTS = builtins.concatStringsSep ":" (
            map (input: input.outPath) (
              builtins.attrValues (builtins.removeAttrs inputs [ "self" ])
            )
          );

          packages = with pkgs; [
            rustc
            cargo
            rustfmt
            clippy
            pkg-config
            alsa-lib
            SDL2 # graphical DOS view (sdl2-sys finds it via pkg-config)
            pipewire # provides the ALSA -> PipeWire pcm plugin for playback
            python3 # for the tools/ reverse-engineering scripts
          ];
          # cpal dlopen/links libasound at run time; ALSA's "default" pcm is
          # routed to PipeWire on this system, so playback reaches the speakers.
          LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath libs;
        };
      });
}
