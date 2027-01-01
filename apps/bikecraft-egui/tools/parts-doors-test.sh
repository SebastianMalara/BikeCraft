#!/bin/sh
# A made-up bad call graph for parts-doors.awk: a deferred helper that startup
# code calls, and what that helper calls, must stay in the primary module.
# Wrong-door calls (one family's door calling another family's module) and
# transitive leaks (a deferred function calling a helper that startup also
# calls) must also stay in primary. Only functions called solely from their own
# door, or from another deferred function that is itself kept, are deferred.
set -eu
graph=$(cat <<'DOT'
  "a::forms::lazy_officina::workshop" [style="filled", fillcolor="white"];
  "a::forms::lazy_officina::shared" [style="filled", fillcolor="white"];
  "a::forms::lazy_officina::child" [style="filled", fillcolor="white"];
  "a::forms::lazy_compare::ok" [style="filled", fillcolor="white"];
  "a::forms::lazy_ispezione::build" [style="filled", fillcolor="white"];
  "a::forms::lazy_ispezione::helper" [style="filled", fillcolor="white"];
  "a::forms::lazy_ispezione::solo" [style="filled", fillcolor="white"];
  "a::forms::lazy_tavola::paper" [style="filled", fillcolor="white"];
  "a::forms::lazy_tavola::shared_helper" [style="filled", fillcolor="white"];
  "a::forms::lazy_tavola::solo" [style="filled", fillcolor="white"];
  "a::forms::officina_door::workshop" -> "a::forms::lazy_officina::workshop";
  "a::forms::officina_door::other" -> "a::forms::lazy_officina::shared";
  "a::app::startup" -> "a::forms::lazy_officina::shared";
  "a::forms::lazy_officina::shared" -> "a::forms::lazy_officina::child";
  "a::forms::compare_door::open" -> "a::forms::lazy_compare::ok";
  "a::forms::ispezione_door::build" -> "a::forms::lazy_ispezione::build";
  "a::forms::lazy_ispezione::build" -> "a::forms::lazy_ispezione::helper";
  "a::forms::ispezione_door::solo" -> "a::forms::lazy_ispezione::solo";
  "a::forms::tavola_door::paper" -> "a::forms::lazy_tavola::paper";
  "a::forms::lazy_tavola::paper" -> "a::forms::lazy_tavola::shared_helper";
  "a::app::startup" -> "a::forms::lazy_tavola::shared_helper";
  "a::forms::tavola_door::solo" -> "a::forms::lazy_tavola::solo";
  "a::forms::tavola_door::wrong" -> "a::forms::lazy_ispezione::build";
  "a::forms::ispezione_door::wrong" -> "a::forms::lazy_tavola::paper";
DOT
)
kept=$(printf '%s\n' "$graph" | awk -f "$(dirname "$0")/parts-doors.awk" | sort | tr '\n' ' ')
want='a::forms::lazy_compare::ok a::forms::lazy_ispezione::solo a::forms::lazy_officina::workshop a::forms::lazy_tavola::solo '
if [ "$kept" != "$want" ]; then
  echo "parts-doors-test: the guard defers what startup or a wrong door calls: $kept" >&2
  exit 1
fi
