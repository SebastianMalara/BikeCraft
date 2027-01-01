# Deferred functions of a wasm-opt call graph: those of the lazy modules that are
# called only from their doors or from one another. Run: awk -f parts-doors.awk graph
# (DOOR_LOG=1 lists on stderr each call that keeps a function in the primary module).
  /\[style="filled", fillcolor="white"\]/ && /(lazy_compare|lazy_drive|lazy_parts_shapes|lazy_officina|lazy_member_mass|lazy_ispezione|lazy_tavola)/ { split($0, q, "\""); selected[q[2]]=1 }
  /" -> "/ && /(lazy_compare|lazy_drive|lazy_parts_shapes|lazy_officina|lazy_member_mass|lazy_ispezione|lazy_tavola)/ { split($0, q, "\""); if (q[4] ~ /(lazy_compare|lazy_drive|lazy_parts_shapes|lazy_officina|lazy_member_mass|lazy_ispezione|lazy_tavola)/) { from[++n]=q[2]; to[n]=q[4] } }
  END {
    do {
      changed=0
      for (i=1; i<=n; i++) {
        # The workshop has one door; the other families share the rest.
        door = to[i] ~ /lazy_officina/ ? "forms::officina_door::" : "(forms::compare_door::|trasmissione::drive_door::|componenti::deferred::|forms::officina_door::|forms::member_mass_door::|forms::ispezione_door::|forms::tavola_door::)"
        if (selected[to[i]] && !selected[from[i]] && from[i] !~ door) {
          if (ENVIRON["DOOR_LOG"] != "") print from[i] " -> " to[i] > "/dev/stderr"
          delete selected[to[i]]; changed=1
        }
      }
    } while (changed)
    for (name in selected) if (selected[name]) print name
  }
