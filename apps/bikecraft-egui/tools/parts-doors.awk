# Deferred functions of a wasm-opt call graph: those of the lazy modules that are
# called only from their own doors or from one another. Run: awk -f parts-doors.awk graph
# (DOOR_LOG=1 lists on stderr each call that keeps a function in the primary module).
# Each lazy family has exactly one door; a call from any other caller keeps the
# function in the primary module, as the old guard did before the new doors existed.
  /\[style="filled", fillcolor="white"\]/ && /(lazy_compare|lazy_drive|lazy_parts_shapes|lazy_officina|lazy_member_mass|lazy_ispezione|lazy_tavola)/ { split($0, q, "\""); selected[q[2]]=1 }
  /" -> "/ && /(lazy_compare|lazy_drive|lazy_parts_shapes|lazy_officina|lazy_member_mass|lazy_ispezione|lazy_tavola)/ { split($0, q, "\""); if (q[4] ~ /(lazy_compare|lazy_drive|lazy_parts_shapes|lazy_officina|lazy_member_mass|lazy_ispezione|lazy_tavola)/) { from[++n]=q[2]; to[n]=q[4] } }
  function door_for(name) {
    if (name ~ /lazy_officina/) return "forms::officina_door::"
    if (name ~ /lazy_compare/) return "forms::compare_door::"
    if (name ~ /lazy_drive/) return "trasmissione::drive_door::"
    if (name ~ /lazy_parts_shapes/) return "componenti::deferred::"
    if (name ~ /lazy_member_mass/) return "forms::member_mass_door::"
    if (name ~ /lazy_ispezione/) return "forms::ispezione_door::"
    if (name ~ /lazy_tavola/) return "forms::tavola_door::"
    return "a^"
  }
  END {
    do {
      changed=0
      for (i=1; i<=n; i++) {
        door = door_for(to[i])
        if (selected[to[i]] && !selected[from[i]] && from[i] !~ door) {
          if (ENVIRON["DOOR_LOG"] != "") print from[i] " -> " to[i] > "/dev/stderr"
          delete selected[to[i]]; changed=1
        }
      }
    } while (changed)
    for (name in selected) if (selected[name]) print name
  }
