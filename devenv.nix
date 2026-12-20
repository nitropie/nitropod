{
  pkgs,
  inputs,
  bikeshed,
  ...
}:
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
    checkBeadRefs = {
      excludes = [ "^man/" ];
      excludePrefixes = [ "man/" ];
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

  git-hooks.hooks.check-nix-boundary = {
    enable = true;
    entry = "check-nix-boundary";
    pass_filenames = false;
    files = "^(src|tests|schemas|man|probe)/";
  };

  enterTest = ''
    set -euo pipefail
    check-comments --all
    check-bead-refs --all
    check-nix-boundary
    cargo test
    cargo build --release
  '';
}
