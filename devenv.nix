{
  pkgs,
  inputs,
  bikeshed,
  ...
}:
let
  beadContentPattern = "bad-penguin-[A-Za-z0-9][A-Za-z0-9._-]*|(?<![\\w:])\\((?:[a-z]{2,}[0-9][a-z0-9]*|[a-z]*[0-9][a-z0-9]*[a-z][a-z0-9]*|[a-z]{2,3}(?=\\.[1-9][0-9]*(?:\\.|\\))))(?:\\.[0-9][a-z0-9]*)+\\)";
  beadPathPattern = "bad-penguin-[A-Za-z0-9][A-Za-z0-9._-]*|(?<![A-Za-z0-9])(?:[a-z]{2,}[0-9][a-z0-9]*|[a-z]*[0-9][a-z0-9]*[a-z][a-z0-9]*)\\.[0-9]+[a-z0-9]*(?![A-Za-z0-9])";
in
{
  imports = [
    bikeshed.devenvModules.recommended
    inputs.nitropie-devenv.devenvModules.recommended
    inputs.nitropie-devenv.devenvModules.rust
  ];

  nitropie = {
    checkComments = {
      excludes = [ "^man/" ];
      skipPrefixes = [ "man/" ];
    };
  };

  scripts.check-nix-boundary.exec = ''
    paths=(src tests schemas probe)
    for optional in man tools docs; do
      if [ -d "$optional" ]; then
        paths+=("$optional")
      fi
    done
    status=0
    git grep -inE '(^|[^[:alnum:]_])(nix|nixos)([^[:alnum:]_]|$)|/nix/' -- "''${paths[@]}" || status=$?
    if [ "$status" -eq 0 ]; then
      echo "check-nix-boundary: forbidden Nix reference found in crate sources" >&2
      exit 1
    elif [ "$status" -ne 1 ]; then
      echo "check-nix-boundary: git grep failed with status $status" >&2
      exit "$status"
    fi
  '';

  scripts.check-plugin-boundary.exec = ''
    exec "$DEVENV_ROOT/hack/check-plugin-boundary.sh" "$@"
  '';

  scripts.check-plugin-boundary-test.exec = ''
    exec "$DEVENV_ROOT/hack/check-plugin-boundary-test.sh" "$@"
  '';

  git-hooks.hooks = {
    check-nix-boundary = {
      enable = true;
      entry = "check-nix-boundary";
      pass_filenames = false;
      files = "^(src|tests|schemas|man|probe|tools|docs)/";
    };
    check-plugin-boundary = {
      enable = true;
      entry = "check-plugin-boundary";
      pass_filenames = false;
      files = "^(src|tests|schemas|probe|tools|nix|docs|hack)/";
    };
    check-plugin-boundary-test = {
      enable = true;
      entry = "check-plugin-boundary-test";
      pass_filenames = false;
      files = "^hack/";
    };
    "check-bead-refs" = {
      enable = true;
      entry = beadContentPattern;
      language = "pygrep";
      pass_filenames = true;
      types = [ "text" ];
      files = "\\.(rs|c|cc|cpp|cxx|h|hh|hpp|py|nix|sh|bash|zsh|json)$";
      excludes = [
        "^deps/"
        "^man/"
      ];
    };
    "check-bead-paths" = {
      enable = true;
      entry = "bead identifiers are not allowed in file or directory names";
      language = "fail";
      pass_filenames = true;
      files = beadPathPattern;
      excludes = [ "^deps/" ];
    };
  };

  enterTest = ''
    set -euo pipefail
    check-comments --all
    prek run check-bead-refs check-bead-paths --all-files
    check-nix-boundary
    check-plugin-boundary-test
    check-plugin-boundary
    cargo test
    cargo build --release
  '';
}
