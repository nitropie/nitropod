{
  lib,
  rustPlatform,
  clippy,
  rustfmt,
}:

let
  src = lib.fileset.toSource {
    root = ../.;
    fileset = lib.fileset.unions [
      ../Cargo.toml
      ../Cargo.lock
      ../src
      ../tests
      ../schemas
    ];
  };
in
rustPlatform.buildRustPackage {
  pname = "nitropod";
  version = "0.1.0";

  inherit src;

  cargoLock.lockFile = src + "/Cargo.lock";

  nativeBuildInputs = [
    clippy
    rustfmt
  ];

  doCheck = true;

  checkPhase = ''
    runHook preCheck

    cargo test
    cargo clippy --all-targets -- -D warnings
    cargo fmt --check

    runHook postCheck
  '';

  meta = {
    description = "Nitropie launch option configurator";
    license = lib.licenses.gpl3Only;
    platforms = lib.platforms.linux;
    mainProgram = "nitropod";
  };
}
