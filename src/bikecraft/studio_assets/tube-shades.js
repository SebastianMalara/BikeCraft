// Ordinary members have separated lightness levels. Extra and family members
// derive theirs from their ID, so removing a neighbour never recolours a tube.
const levels = {
  bb_shell: .32, top_tube: .43, down_tube: .36, seat_tube: .53,
  head_tube: .58, fork: .64, fork_steerer: .48, fork_crown: .50,
  fork_blade_left: .42, fork_blade_drive: .63, fork_blade_right: .63,
  seatstay_left: .39, seatstay_drive: .46, chainstay_left: .49, chainstay_drive: .55,
  seat_bridge: .61, chain_bridge: .41,
  "captain-seat": .53, "stoker-seat": .37, "stoker-top": .61,
  boom: .47, head: .58, "chain-stay": .55, "seat-stay": .43,
};
const members = [
  "[data-special-member]", "[data-extra-tube]", "[data-rear-part]",
  "[data-proxy-stay]", "[data-tube]:not([data-seat-sleeve])",
  '[data-view-part="bb_shell"]', '[data-view-part="head_tube"]', '[data-view-part="fork"]',
  '[data-component="fork"][data-front-end]',
].join(",");

function lightness(id) {
  if (Object.hasOwn(levels, id)) return levels[id];
  let hash = 0x811c9dc5;
  for (const character of id) hash = Math.imul(hash ^ character.codePointAt(0), 0x01000193);
  // Mix the low bits as sequential tube IDs would otherwise cluster.
  hash = Math.imul(hash ^ (hash >>> 16), 0x45d9f3b);
  return .34 + ((hash ^ (hash >>> 16)) >>> 0) / 0x100000000 * .30;
}

export function applyTubeShades(svg, project) {
  const paint = (project?.frame ?? project)?.appearance;
  for (const member of svg.querySelectorAll(members)) {
    const {specialMember, extraTube, rearPart, proxyStay, tube, viewPart, frontEnd} = member.dataset;
    if (rearPart?.startsWith("dropout")) continue;
    const rearTube = rearPart?.replace(/^(chain|seat)_(left|drive)$/, "$1stay_$2");
    const id = specialMember ?? (extraTube && "extra:" + extraTube) ??
      rearTube ?? proxyStay ?? tube ?? viewPart ?? frontEnd;
    const part = id.startsWith("seatstay_") || id === "seat_bridge" ? "seat_stays"
      : id.startsWith("chainstay_") || id === "chain_bridge" ? "chain_stays"
      : frontEnd ? "fork" : id;
    const hue = paint?.colors?.[part] ?? paint?.base ?? "#40644f";
    const shape = member.matches("polyline") ? member : member.firstElementChild;
    if (!shape?.matches("path,polygon,rect,circle,polyline")) continue;
    shape.dataset.studioShade = shape.matches("polyline") ? "stroke" : "fill";
    shape.style.setProperty("--tube-shade", `oklch(from ${hue} ${lightness(id)} min(c, 0.065) h)`);
    member.setAttribute("data-shaded-member", "");
  }
}
