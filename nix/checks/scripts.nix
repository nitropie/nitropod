{ pkgs }:
pkgs.lib.sources.sourceFilesBySuffices ./. [ ".py" ]
