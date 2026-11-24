// Dimension lines and witness ticks in the diagrams' 306 × 152 coordinate system.
export function horizontal(field, left, right, y, x = (left + right) / 2, badgeY = y) {
  return [field, `M${left} ${y} H${right} M${left} ${y - 4} v8 M${right} ${y - 4} v8`, x, badgeY];
}

export function vertical(field, top, bottom, x, y = (top + bottom) / 2, badgeX = x) {
  return [field, `M${x} ${top} V${bottom} M${x - 4} ${top} h8 M${x - 4} ${bottom} h8`, badgeX, y];
}

export function circle(x, y, r) {
  return `M${x - r} ${y} a${r} ${r} 0 1 0 ${2*r} 0 a${r} ${r} 0 1 0 ${-2*r} 0 Z`;
}
