export const fork = {
  id: "panel-fork", copy: "mounted.fork", icon: "fork", format: "wide",
  layout: [
    {mount: "#front-end-fork", rows: {advanced: ["#front-end-fork > .component-notes"]}},
  ],
  components: [
    ["fork", ["steerer_diameter_mm", "fork_blade_diameter_mm", "fork_hub_old_mm"]],
  ],
  diagrams: [
    {
      mount: "#front-end-fork", description: "diagram.fork",
      parts: [
        "M140 20 H152 V58 H140 Z",
        "M117 116 L120 70 Q121 61 130 56 L141 50 H152 L166 56 Q173 60 174 70 L179 117 L172 122 L162 75 Q147 61 132 75 L122 122 Z",
        "M122 117 a4 4 0 1 1 -8 0 a4 4 0 1 1 8 0 Z",
        "M180 117 a4 4 0 1 1 -8 0 a4 4 0 1 1 8 0 Z",
      ],
      fields: [
        ["front-end-steerer_diameter_mm", "M140 18 h12 M140 14 v8 M152 14 v8", 170, 19],
        ["front-end-fork_blade_diameter_mm", "M111 95 l15 3 M112 91 l-2 8 M127 94 l-2 8", 95, 94],
        ["front-end-fork_hub_old_mm", "M116 130 h60 M116 126 v8 M176 126 v8", 146, 130],
      ],
    },
    {
      mount: "#fork-dimensions", description: "diagram.forkSide",
      parts: [
        "M115 23 L124 19 L139 49 L128 54 Z",
        "M127 48 Q133 43 140 45 L148 61 Q154 91 179 113 Q184 119 177 123 L171 123 Q146 106 136 77 Z M179 117 a3 3 0 1 1 -6 0 a3 3 0 1 1 6 0 Z",
      ],
      guides: "M120 22 L161 125 M133 48 H110 M176 117 H118",
      fields: [
        ["field-fork_length", "M119 56 L158 124 M115 58 l8 -4 M154 126 l8 -4", 133, 91],
        ["field-fork_offset", "M158 124 L176 117 M157 120 l3 8 M175 113 l3 8", 181, 130],
      ],
    },
    {
      mount: "#fork-axle-fit", description: "diagram.fork",
      parts: [
        "M107 20 L137 13 L167 72 Q177 93 162 103 Q145 114 133 91 Z M157 83 a8 8 0 1 1 -16 0 a8 8 0 1 1 16 0 Z",
      ],
      fields: [
        ["front-end-fork_axle_diameter_mm", "M141 83 h16 l22 17", 190, 104],
      ],
    },
    {
      mount: "#fork-suspension-measures", description: "diagram.forkSide",
      parts: [
        "M104 22 L120 18 L137 67 L121 73 Z",
        "M112 64 L139 56 L160 126 Q160 133 152 135 L137 139 Q131 140 129 133 Z M150 125 a4 4 0 1 1 -8 0 a4 4 0 1 1 8 0 Z",
        "M111 63 L139 55 L142 64 L114 73 Z",
      ],
      fields: [
        ["front-end-fork-travel_mm", "M154 18 l25 89 M150 19 l8 -2 M175 108 l8 -2", 175, 64],
        ["front-end-fork-compression_mm", "M93 28 l11 40 M89 29 l8 -2 M100 69 l8 -2", 92, 50],
      ],
    },
  ],
};
