{
  description = "3D models, drawn in Rust";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    flake-utils.url = "github:numtide/flake-utils";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
    # OrcaSlicer's source, at the version of orca-slicer below: for looking up settings
    # and for its bundled profiles. Not built.
    orca-source = {
      url = "github:OrcaSlicer/OrcaSlicer/ced396fedc05842467f147ec67e926e4eb577faf";
      flake = false;
    };
  };

  outputs =
    {
      flake-utils,
      nixpkgs,
      orca-source,
      rust-overlay,
      ...
    }:
    flake-utils.lib.eachDefaultSystem (
      system:
      let
        overlays = [ (import rust-overlay) ];
        pkgs = import nixpkgs { inherit system overlays; };

        # For crates/, with the target the generator is to run in a browser as.
        rust = pkgs.rust-bin.stable.latest.default.override {
          extensions = [
            "rust-analyzer"
            "rust-src"
          ];
          targets = [ "wasm32-unknown-unknown" ];
        };

        # nixpkgs is still on 2.4.2, and building 2.5 from source needs new
        # dependencies that aren't packaged yet, so wrap the upstream AppImage.
        # https://github.com/NixOS/nixpkgs/issues/585538
        #
        # A nightly, for its Snapmaker U1 filament sync: it matches a spool's
        # sub-type (Matte, Silk, SnapSpeed) to a preset, which no release does
        # yet (OrcaSlicer#16300). Go back to a release once one has it; keep
        # orca-source at the commit this was built from.
        #
        # The nightly's URL serves each night's build in turn, so this hash
        # holds only while this AppImage stays in the store: the dev shell
        # keeps it there (see ORCA_APPIMAGE), for direnv's GC root to hold.
        orca-appimage = pkgs.fetchurl {
          url = "https://github.com/OrcaSlicer/OrcaSlicer/releases/download/nightly-builds/OrcaSlicer_Linux_AppImage_Ubuntu2404_nightly.AppImage";
          hash = "sha256-8gyOVzht9r0O/9OqQqE87UnoLObaRBegGvnkqxVdxY8=";
        };
        orca-slicer =
          let
            pname = "orca-slicer";
            version = "2.6.0-dev-ced396f";
            src = orca-appimage;
            contents = pkgs.appimageTools.extract { inherit pname version src; };
          in
          pkgs.appimageTools.wrapType2 {
            inherit pname version src;
            extraPkgs = p: [
              p.webkitgtk_4_1
              p.libsoup_3
              p.glib-networking
              p.gst_all_1.gstreamer
              p.gst_all_1.gst-plugins-base
              p.gst_all_1.gst-plugins-good
              p.gst_all_1.gst-plugins-bad
            ];
            extraInstallCommands = ''
              install -Dm444 ${contents}/*.desktop -t $out/share/applications
              substituteInPlace $out/share/applications/*.desktop \
                --replace-fail "Exec=AppRun" "Exec=orca-slicer"
              cp -r ${contents}/usr/share/icons $out/share/
            '';
          };

        # Every font a model names.
        fonts = [
          pkgs.liberation_ttf
          pkgs.gyre-fonts
          pkgs.orbitron
        ];

        # What the page in web/ draws with.
        three-js = pkgs.fetchzip {
          url = "https://registry.npmjs.org/three/-/three-0.188.0.tgz";
          hash = "sha256-nmdQn2XXbx8PEFrIsIIivZrUuhRgfC/2mPSQTGRknPQ=";
        };

        # The fonts the projects name, for the page to load: a browser gives
        # wasm none of its system's. Their licenses go with them.
        web-fonts = pkgs.runCommand "web-fonts" { } ''
          mkdir $out
          cp ${pkgs.liberation_ttf}/share/fonts/truetype/LiberationSans-Bold.ttf $out/
          cp ${pkgs.gyre-fonts}/share/fonts/opentype/texgyre{bonum-bold,schola-bold,heros-bold,termes-regular,termes-bold,termes-bolditalic}.otf $out/
          cp "${pkgs.orbitron}/share/fonts/opentype/Orbitron Bold.otf" $out/orbitron-bold.otf
        '';

        # Include native dependencies for the Python packages with uv.
        uv = pkgs.symlinkJoin {
          name = "uv";
          paths = [ pkgs.uv ];
          nativeBuildInputs = [ pkgs.makeWrapper ];
          postBuild = ''
            wrapProgram $out/bin/uv --prefix LD_LIBRARY_PATH : ${
              pkgs.lib.makeLibraryPath (
                with pkgs;
                [
                  stdenv.cc.cc.lib
                  zlib
                ]
              )
            }
          '';
        };

        # A small TUI: pick a project of crates/ or a G-code script
        # with fzf, then open, generate, preview or upload it.
        f = pkgs.writeShellApplication {
          name = "f";
          runtimeInputs =
            with pkgs;
            [
              curl
              fd
              freecad
              fzf
              git
              inotify-tools
              jq
              ncurses
              prusa-slicer
              util-linux
              xdg-utils
            ]
            ++ [
              orca-slicer
              # It builds crates/cli, to draw with.
              rust
              stdenv.cc
              uv
            ];
          text = builtins.readFile ./nix/f.sh;
        };

      in
      {
        # Its web app, for `just web-solidcraft`. Not in the shell, as it's large.
        packages.solidcraft-web = pkgs.fetchzip {
          url = "https://github.com/tangency-labs/solidcraft/releases/download/v0.77.0/solidcraft-web-0.77.0.zip";
          hash = "sha256-/gbTKcb7SPWBYV+H8ApecZDiWnZPBtCV9NzeII3hv0c=";
        };

        devShells.default = pkgs.mkShell {
          packages =
            with pkgs;
            [
              binaryen
              cargo-edit
              cargo-machete
              cargo-nextest
              freecad
              jq
              just
              prusa-slicer
              ruff
              tombi
              ty
              typst
              unzip
              util-linux
              # The version crates/web asks for.
              wasm-bindgen-cli_0_2_130
              xdg-utils
            ]
            ++ [
              f
              orca-slicer
              rust
              uv
            ];

          # src/libslic3r/PrintConfig.cpp defines every setting; resources/profiles holds
          # the presets Orca copies into ~/.config/OrcaSlicer/system.
          ORCA_SOURCE = orca-source;
          # Unused, but keeps the downloaded AppImage alive alongside the shell, so a
          # rebuild of orca-slicer (after a nixpkgs update, say) needn't fetch it again
          # from a URL that has since moved on.
          ORCA_APPIMAGE = orca-appimage;

          # For the page in web/: crates/serve reads these.
          THREE_JS = three-js;
          WEB_FONTS = web-fonts;

          FONTCONFIG_FILE = pkgs.makeFontsConf { fontDirectories = fonts; };
        };
      }
    );
}
