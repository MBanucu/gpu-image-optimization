{
  description = "Dev environment for OxiMedia Rust project";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    rust-overlay.url = "github:oxalica/rust-overlay";
    utils.url = "github:numtide/flake-utils";
  };

  outputs = { self, nixpkgs, rust-overlay, utils }:
    utils.lib.eachDefaultSystem (system:
      let
        overlays = [ (import rust-overlay) ];
        pkgs = import nixpkgs {
          inherit system overlays;
          config = { allowUnfree = true; };
        };
        
        # Define the rust toolchain (stable, but you can swap to nightly if needed)
        rustToolchain = pkgs.rust-bin.stable.latest.default.override {
          extensions = [ "rust-src" "rust-analyzer" "clippy" ];
        };
        
        # Define VS Code with the WGSL and Nix extensions
        my-vscode = pkgs.vscode-with-extensions.override {
          vscodeExtensions = with pkgs.vscode-extensions; [
            # Standard WGSL extension from nixpkgs
            wgsl-analyzer.wgsl-analyzer
            # Nix IDE extension
            jnoortheen.nix-ide
            # You can also add rust-analyzer if not already globally installed
            rust-lang.rust-analyzer
          ];
        };
      in
      {
        devShells.default = pkgs.mkShell {
          buildInputs = with pkgs; [
            rustToolchain
            pkg-config
            # Latest FFmpeg with all features enabled
            ffmpeg-full
            # Required for bindgen
            clang
            libclang.lib
            # Vulkan support for oximedia-gpu
            vulkan-loader
            vulkan-tools
            # Even though OxiMedia is pure Rust, 
            # some image-processing crates use system optimizations.
            stdenv.cc
            # Nix development tools
            nil          # Language Server for Nix
            nixpkgs-fmt  # Formatter for Nix
            wgsl-analyzer
            my-vscode  # Add the wrapped VS Code to your shell environment
            bashInteractive
          ];

          shellHook = ''
            echo "🦀 OxiMedia development shell loaded!"
            echo "Rust version: $(rustc --version)"
            echo "Type 'code .' to start VS Code with WGSL support"
          '';

          # Required for rust-analyzer to find the standard library source
          LIBCLANG_PATH = "${pkgs.libclang.lib}/lib";
          BINDGEN_EXTRA_CLANG_ARGS = "-I${pkgs.ffmpeg-full.dev}/include";
          LD_LIBRARY_PATH = "${pkgs.vulkan-loader}/lib";
          XDG_DATA_DIRS = "${pkgs.gsettings-desktop-schemas}/share/gsettings-schemas/${pkgs.gsettings-desktop-schemas.name}:${pkgs.gtk3}/share/gsettings-schemas/${pkgs.gtk3.name}:/run/opengl-driver/share:/run/current-system/sw/share";
        };
      });
}
