# Metal starter projects

In Studio, open **New project**, choose **Metal starters** as the starting
geometry, then select **Purpose**, **Archetype**, and **Size**. A blank name uses
the localized archetype and size. Create opens an ordinary editable frame
document with nominal wheels and fork dimensions. The **Geometry evidence**
editor shows the assumptions and this reference for the individual dimensions.
Downloading the project as JSON preserves the evidence and setup.

The application ships six archetypes with individually authored S, M and L
targets. Sizes describe relative frame fit within an archetype. Check a rider's
fit, standover, intended steering range and installed component clearances
before choosing a size or making parts. The aluminium and steel labels
describe design intentions. The documents specify geometry, with no material
strength, grade, heat treatment or weld qualification. The generic fork is a
geometry envelope. Suspension movement, mudguards, brakes, drivetrain,
racks, luggage and rider equipment require their own configurations and checks.

CLI users can run `bikecraft project-presets` to discover the IDs and
`bikecraft new --preset metal_endurance_road_m` to write a starter as JSON.
Single-user MCP offers the same choices through `project_presets` and
`project_new`. Online Studio solves and edits with WASM. STEP export is
available through the native app or the local CAD toolchain.

## Official reference datums

[ISO 5775-1:2023, §1](https://www.iso.org/standard/80740.html) defines the
tyre designation and dimensional conventions used for the nominal wheel
envelopes. The dimensions below use width–bead-seat diameter. Tyre height was
set equal to width as a BikeCraft envelope assumption. The inflated tyre on
its actual rim may have different dimensions.
[SHIS, 2013, p. 1](https://www.cyclegear.com/assets/0005/9366/Standardized_Headset_Identification_System.pdf)
gives the straight semi-integrated 44 mm interface used for the nominal
headset envelope. We use 52 mm head-tube OD, 44 mm bore, and an authored
lower stack of 8 mm on aluminium and 12 mm on steel.
[Front Suspension, Set Sag, air spring](https://docs.sram.com/en-US/publications/5ODr3E6BhL1uWDnWhq4ATB/UM%20-%20Suspension?models=fs-rcn-rl-a1)
describes the conversion from target sag percentage to movement. Travel,
full axle-to-crown distance and target sag are authored inputs for this study.

The manufacturer charts below were reviewed for fit and handling envelopes.
Commercial names appear here as source credits. Each row describes the
comparison and the intentional departures of the original designs.

| Archetype | Official comparison chart and relevant datums | Result of the comparison |
| --- | --- | --- |
| Aluminium endurance road | [Giant Contend AR 1, 2026, p. 1, Geometry](https://static.giant-bicycles.com/pdf/giant-contend-ar-1-en-us-4061.pdf) | The pilot spans 555–608 mm stack, 371–399 mm reach and 52–56 mm trail. The chart spans approximately 559–638, 376–399 and 56–61 mm. The small pilot has a slightly lower and shorter fit and the larger sizes have slightly quicker steering. The 421 mm rear centre allows the nominal 32 mm tyre. |
| Aluminium gravel | [Giant Revolt 1, 2026 UK, Geometry, short and long positions](https://www.giant-bicycles.com/gb/revolt-1?partnumber=9080014115) | The pilot's 1029–1069 mm wheelbase, 64–69 mm trail and 42 mm tyre overlap the chart's 1025–1071 mm, 65–75 mm and 42 mm. Its 437 mm rear centre stays fixed. The S fit is a little lower and shorter than the first charted size. |
| Aluminium 29er trail hardtail | [Giant Fathom 29, 2025 Canada, Geometry and fork specification](https://www.giant-bicycles.com/ca/fathom-29-2025?partnumber=1043006124) | The pilot spans 417–467 mm reach with 114–118 mm trail at reference sag, compared with published S–L reach of 425–470 mm and 122 mm trail. The longer rear centre adds tyre room. Standover uses the pilot's explicit midpoint datum and may differ from the chart's standover datum. |
| Aluminium city diamond | [Giant Escape Disc 2, 2025 US, Geometry](https://www.giant-bicycles.com/us/escape-disc-2-2025) | The pilot's 552–608 mm stack and 399–427 mm reach overlap 538–613 and 406–423 mm. The pilot has 62–68 mm nominal trail compared with 69–76 mm in the chart. The tall front fit and long rear centre give more room for upright fit and tyre clearance. |
| Steel gravel and bikepacking | [Surly Straggler 700c, black, Frame Geometry](https://surlybikes.com/products/straggler-700c-black) and [Fairlight Frame Geometries, v3.0, 14 Aug 2025, Secan 3.0, p. 6](https://media.fairlightcycles.com/wp-content/uploads/2025/08/Fairlight-Frame-Geometries-2025.pdf#page=6) | The pilot's 562–623 mm stack and 373–401 mm reach sit within the Secan chart's combined fit envelope. Its 68–73 mm trail is near the higher-trail end of that chart. Its 450 mm rear centre adds room for a nominal 47 mm tyre and a luggage study compared with the Straggler's shown 425–430 mm rear centres. |
| Steel loaded touring | [Surly Disc Trucker 26″, Hi-Viz Black, Frame Geometry](https://surlybikes.com/products/disc-trucker-26-hi-viz-black) | The pilot overlaps the chart's 515–613 mm stack and 362–388 mm reach, with the largest pilot extending to 394 mm reach. The pilot uses 584 mm BSD, a 466 mm rear centre and 51–56 mm trail for the loaded fit study. The cited model's smaller wheels and 450 mm rear centre are independent references. |

The secondary references help distinguish the intended fit from each
comparator's specific setup.

- **Road.** The endurance study has a similar stack and longer rear centre
  than the secondary carbon chart. Its 52–56 mm trail is shorter than that
  chart's 61–68 mm nominal range. [LightCarbon LCR018-D, Geometry](https://www.lightcarbon.com/lightcarbon-aero-endurance-disc-brake-road-carbon-frameset-with-integrated-handlebar_p268.html)
- **Gravel.** The pilot overlaps the secondary chart's 543–627 mm stack
  range and places its L size slightly beyond that chart's largest reach.
  The pilot uses 42 mm tyres, below the chart's stated 50 mm nominal
  622 BSD tyre capacity. [LightCarbon LCG071-PRO, Geometry and specification](https://www.lightcarbon.com/lightcarbon-new-gravel-frameset-with-integrated-handlebar_p170.html)
- **Trail.** The pilot has a longer wheelbase, slacker head angles and higher
  trail than the published XC hardtail. The two use similar nominal
  tyre envelopes and the same rear OLD. [LightCarbon LCM914, Geometry and specification](https://www.lightcarbon.com/lightcarbon-29er-hardtail-frame-lcm914-full-hidden-internal-cable-routing_p216.html)
- **City.** The step-through comparator has a similar wheelbase and 38 mm
  tyre envelope. Its frame has shorter reach, and its dropped frame yields
  a much lower standover than the authored diamond frame. [Liv Alight Disc 2 City, 2025 UK, p. 1](https://static.giant-bicycles.com/pdf/liv-alight-disc-2-city-en-gb-3816.pdf)
- **Bikepacking.** The published 408 mm fork and higher 60 mm offset on the
  all-road comparator produce lower trail than the bikepacking pilot.
  The shared fit range still overlaps. [Fairlight Frame Geometries, v3.0, Faran 2.0 and 2.5, p. 7](https://media.fairlightcycles.com/wp-content/uploads/2025/08/Fairlight-Frame-Geometries-2025.pdf#page=7)
- **Touring.** The pilot's 45 mm tyre lies within the chart's stated 38–47 mm
  range for 584 BSD. The pilot has more trail than the chart's low-trail
  front-load design. [Soma Grand Randonneur Disc V3, Technical Specs and FAQ](https://www.somafab.com/shop/soma-frameset-grand-randonneur-disc-moss-green-5688)

For scale, the official aluminium catalog includes 35–38 mm top stock and
40 mm-class down stock. The official steel catalog lists round down stock
in 28.6 and 35 mm classes with butted walls. The pilot uses the existing
BikeCraft nominal round stock with constant walls and generic lengths.
[Dedacciai Aluminium, rev. 01/2017, PDF pp. 4–6](https://dedacciai.com/media/wysiwyg/download/cataluminum.pdf)
· [Columbus Tube Specifications, round SL and Spirit/Life sections](https://www.columbus1919.com/pages/tube-specifications)

Non-official design guidance from Sheldon Brown is used for interpreting the
design tradeoffs and rider checks. See [Revisionist Theory of Bicycle
Sizing](https://www.sheldonbrown.com/frame-sizing.html) for fit and standover,
and [Bicycle Glossary](https://www.sheldonbrown.com/gloss_tp-z.html) for trail
and toe overlap. BikeCraft authored the numerical targets.

## Authored dimensions and derivations

The [shared starter data](../../src/bikecraft/data/metal_starters.json) records
all size inputs and their field notes. Stack and reach run from BB centre to
head-tube top in the frame coordinates. Each archetype independently grades
stack, reach, physical seat-tube length, head angle and seat-chord angle. The
shorter sizes use steeper seat angles and generally slacker steering angles.
Standover is the ground-to-top height at mid-chord on the top tube.

| Archetype | S / M / L stack × reach (mm) | Tyre | Reference fork A–C / offset (mm) | Rear centre / BB drop (mm) |
| --- | --- | --- | --- | --- |
| Aluminium endurance road | 555×371 / 581×385 / 608×399 | 32–622 | 377 / 51 | 421 / 76 |
| Aluminium gravel | 560×377 / 587×392 / 615×405 | 42–622 | 401 / 51 | 437 / 77 |
| Aluminium 29er trail hardtail | 608×417 / 626×442 / 646×467 | 58–622 | 500.120 / 46 | 447 / 60 |
| Aluminium city diamond | 552×399 / 580×413 / 608×427 | 38–622 | 395 / 49 | 447 / 70 |
| Steel gravel and bikepacking | 562×373 / 592×386 / 623×401 | 47–622 | 412 / 51 | 450 / 76 |
| Steel loaded touring | 549×367 / 580×380 / 612×394 | 45–584 | 406 / 57 | 466 / 67 |

- **Front end.** The chosen A–C and offsets are nominal rigid-fork envelopes
  except for the trail A–C, which is an effective distance at reference sag.
  Fork offset and head angle target moderate trail for road and city, greater
  trail for gravel, the highest trail for trail use, and moderate trail on the
  luggage study. The trail fork starts from an authored 530 mm full-extension
  crown-to-axle chord and 120 mm travel. At 25% sag the axle travels 30 mm
  parallel to the steerer. If `F` is the full chord and `R` is offset,
  the effective chord is `hypot(sqrt(F²−R²)−30,R)`. Travel and reference
  sag are retained as fork evidence. Studio solves the bare frame at this
  effective A–C. A suspension travel study needs a configured fork assembly.
- **Head length.** Let `A` be the reference fork chord, `R` the perpendicular
  offset, `H` the head angle, and `L` the lower headset stack. For equal
  front and rear tyre radii, set head length to
  `(stack−BB drop+R cos H)/sin H−L−sqrt(A²−R²)`, rounded to 0.001 mm.
  This puts both axles at level ride height. Trail follows the ground
  projection of the steering axis relative to the front tyre contact.
  See [ground metrics](ground-metrics.md).
- **Wheels and rear centre.** Both wheels in a size use the same nominal
  tyre envelope. Both steel touring wheels use 584 mm BSD to keep a compact
  tyre envelope with a long rear centre. The longer rear centres on
  gravel, trail, city and touring help tyre, heel and luggage spacing.
  BB drops place the nominal bottom bracket 267–309 mm off the ground.
  The rear hub envelope is 142 mm OLD except trail at 148 mm. Bottom-bracket
  widths are 68 mm except trail at 73 mm. These are nominal fit envelopes
  with BikeCraft's default shell and hub proxies.
- **Construction.** Top/down stocks use the plain-round BikeCraft nominal
  catalog entries. Aluminium uses 34.9×1 and 38×1 mm with a 34.9×1.5 mm
  seat tube. Steel uses 28.6×0.9 and 35×1 mm with a 28.6×0.9 mm seat
  tube. The equal top and seat diameters give a saddle that touches
  the seat tube tangentially on both sides. Tubular stays use BikeCraft's
  editable nominal junctions and standard study sections, 19×0.9 mm
  chainstays and 16×0.8 mm seatstays.
  Aluminium gravel lowers the seatstay junction by 45 mm. Gravel, trail,
  bikepacking and touring have mirrored stay bends with a 100 mm centreline radius.
  Chainstay centres start 12 mm inboard of the BB shell ends. Seatstay centres
  start 8 mm from the frame plane on aluminium and 6 mm on steel. This leaves
  the starting sections inside the mating tubes for full cuts. Chainstay
  bends sit at 25% of the chord from the BB. To keep more than 6 mm of tyre
  clearance, the seatstay bends sit at 25% from the seat joint on gravel,
  trail and bikepacking. Touring retains 48%. Outward displacement is
  10, 20, 15 and 10 mm for chainstays and 16, 32, 18 and 15 mm for seatstays,
  respectively.
  Trail lowers the top tube by using 48 mm and 65 mm head and seat axial insets.
  The remaining junction, shell, wall and stay dimensions use the
  documented BikeCraft design defaults. See the [core models](../../src/bikecraft/models.py)
  and [frame solver](../../crates/bikecraft-core/src/geometry.rs).

## Source and rights review

The bundled files contain BikeCraft-authored scalar dimensions and original
solver drawings. Manufacturer sites supply qualitative fit comparisons and
the linked chart datums. BikeCraft bundles no commercial photographs, logos,
drawings, CAD, full geometry rows, size tables or source data packages. The
starter names are generic and carry no endorsement or manufacturing-origin
claim.

- **Site terms.** Access for this pilot was ordinary consultation of publicly
  linked material. The bundle contains only original designs and links.
  Recheck applicable site terms and obtain written permission before a future
  import of any source asset or data package.
- **Copyright.** Use of dimensional facts for comparison is distinct from
  redistributing creative expression, illustrations or the selection and
  arrangement of a chart. See [US Copyright Office Circular 33, pp. 2–3](https://www.copyright.gov/circs/circ33.pdf).
- **Database rights.** No bulk or repeated systematic chart extraction was
  used. EU database protection is a separate consideration from copyright
  in an individual value. See [Directive 96/9/EC, arts. 3 and 7](https://eur-lex.europa.eu/eli/dir/1996/9/2019-06-06/eng).
- **Trademarks.** Names of reference frames are used to identify the cited
  material in this document. The products and project documents use generic
  labels. See [Regulation (EU) 2017/1001, arts. 9 and 14](https://eur-lex.europa.eu/eli/reg/2017/1001/oj/eng).
- **Design rights.** The geometry uses conventional double triangles, round
  tubes and generic interfaces. Source styling and visual details were
  excluded. See [Regulation (EU) 2026/715](https://eur-lex.europa.eu/legal-content/EN/TXT/?uri=CELEX%3A32026R0715).
- **Patents.** The pilot models conventional frame geometry with fixed
  nominal component envelopes. A patent clearance search or freedom-to-operate
  opinion would require a particular manufactured frame and jurisdiction.
