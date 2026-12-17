# Inputs: the guarded functions selected by build-web.sh and Binaryen's
# --print-call-graph. Move a helper only after its last direct caller moves.
# Exports and table entries have callers outside this graph.
BEGIN { FS = "\"" }
NR == FNR {
    if (!moved[$0]) {
        moved[$0] = 1
        queue[++n] = $0
    }
    next
}
/^  "[^"]+" \[style="filled", fillcolor="white"\];$/ { defined[$2] = 1 }
/^  "[^"]+" \[style="filled", fillcolor="gray"\];$/ { shared[$2] = 1; exports++ }
/^  "[^"]+" \[style="filled, rounded"\];$/ { shared[$2] = 1; indirect++ }
/^  "[^"]+" -> "/ {
    edge[$2, ++count[$2]] = $4
    callers[$4]++
}
END {
    # Never expand the split if Binaryen no longer identifies these roots.
    if (!exports || !indirect) exit 1
    for (i = 1; i <= n; i++) {
        caller = queue[i]
        print caller
        for (j = 1; j <= count[caller]; j++) {
            f = edge[caller, j]
            if (--callers[f] == 0 && defined[f] && !shared[f] && !moved[f]) {
                moved[f] = 1
                queue[++n] = f
            }
        }
    }
}
