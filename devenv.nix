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
    if [ -d man ]; then
      paths+=(man)
    fi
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

  git-hooks.hooks = {
    check-nix-boundary = {
      enable = true;
      entry = "check-nix-boundary";
      pass_filenames = false;
      files = "^(src|tests|schemas|man|probe)/";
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
    cargo test
    cargo build --release
  '';
}
