{
  description = "Satz development environment";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    flake-utils.url = "github:numtide/flake-utils";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs = { nixpkgs, flake-utils, rust-overlay, ... }:
    flake-utils.lib.eachDefaultSystem (system:
      let
        pkgs = import nixpkgs {
          inherit system;
          overlays = [ rust-overlay.overlays.default ];
        };
        rust = pkgs.rust-bin.stable.latest.minimal.override {
          extensions = [ "clippy" "rustfmt" "rust-src" "rust-analyzer" ];
          targets = [ "wasm32-unknown-unknown" "x86_64-unknown-linux-musl" ];
        };
        rustc-wrapper = pkgs.writeShellScript "rustc-wrapper" ''
          if [ -d "''${OUT_DIR-}" ]; then
            key=$(cd "$OUT_DIR" && find . -type f -print0 | sort -z | xargs -0r sha256sum | sha256sum | cut -c1-16)
            out=''${XDG_CACHE_HOME:-$HOME/.cache}/satz/out/$key
            if [ ! -d "$out" ]; then
              mkdir -p "''${out%/*}"
              cp -rT --preserve=timestamps "$OUT_DIR" "$out.$$"
              mv -T "$out.$$" "$out" 2>/dev/null || :
            fi
            export OUT_DIR=$out
          fi
          exec ${pkgs.sccache}/bin/sccache "$@"
        '';
        bombadil = pkgs.runCommand "bombadil-0.9.0" { } ''
          install -D ${pkgs.fetchurl {
            url = "https://github.com/antithesishq/bombadil/releases/download/v0.9.0/bombadil-x86_64-linux";
            sha256 = "8c5d4a2963a2856931f3251630c5627b8b5e84cd1c5f02f0198f6db23c00b7a4";
          }} $out/bin/bombadil
        '';
        e2e = {
          packages = with pkgs; [
            nodejs_24
            pnpm
            mupdf
          ];
          PLAYWRIGHT_BROWSERS_PATH = pkgs.playwright-driver.browsers.override {
            withChromium = false;
            withFirefox = true;
            withWebkit = false;
          };
          PLAYWRIGHT_SKIP_VALIDATE_HOST_REQUIREMENTS = "true";
        };
        cargo = {
          packages = [
            rust
            pkgs.sccache
          ];
          RUSTC_WRAPPER = rustc-wrapper;
        };
        native = cargo // {
          packages = cargo.packages ++ (with pkgs; [
            cargo-deny
            mupdf
          ]);
        };
        web = cargo // {
          packages = cargo.packages ++ (with pkgs; [
            cargo-about
            wasm-pack
            wasm-bindgen-cli
            binaryen
            nodejs_24
            pnpm
            typescript
          ]);
          OXLINT_TSGOLINT_PATH = "${pkgs.tsgolint}/bin/tsgolint";
        };
      in {
        devShells.default = pkgs.mkShell (e2e // web // {
          packages = e2e.packages ++ native.packages ++ web.packages ++ [ bombadil ] ++ (with pkgs; [
            python3
            imagemagick
            perl
            librsvg
          ]);
        });
        devShells.rust = pkgs.mkShell native;
        devShells.web = pkgs.mkShell web;
        devShells.e2e = pkgs.mkShell e2e;
        devShells.rules = pkgs.mkShell (e2e // { packages = e2e.packages ++ [ bombadil ]; });
      });
}
