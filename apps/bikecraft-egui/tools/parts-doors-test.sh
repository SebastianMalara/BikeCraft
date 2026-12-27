#!/bin/sh
# A made-up bad call graph for parts-doors.awk: a deferred helper that startup
# code calls, and what that helper calls, must stay in the primary module.
set -eu
graph=$(cat <<'DOT'
  "a::forms::lazy_officina::workshop" [style="filled", fillcolor="white"];
  "a::forms::lazy_officina::shared" [style="filled", fillcolor="white"];
  "a::forms::lazy_officina::child" [style="filled", fillcolor="white"];
  "a::forms::lazy_compare::ok" [style="filled", fillcolor="white"];
  "a::forms::officina_door::workshop" -> "a::forms::lazy_officina::workshop";
  "a::forms::officina_door::other" -> "a::forms::lazy_officina::shared";
  "a::app::startup" -> "a::forms::lazy_officina::shared";
  "a::forms::lazy_officina::shared" -> "a::forms::lazy_officina::child";
  "a::forms::compare_door::open" -> "a::forms::lazy_compare::ok";
DOT
)
kept=$(printf '%s\n' "$graph" | awk -f "$(dirname "$0")/parts-doors.awk" | sort | tr '\n' ' ')
want='a::forms::lazy_compare::ok a::forms::lazy_officina::workshop '
if [ "$kept" != "$want" ]; then
  echo "parts-doors-test: the guard defers what startup code calls: $kept" >&2
  exit 1
fi
