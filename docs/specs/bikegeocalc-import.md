# Bike Geometry Calculator import

Studio's **Import from bikegeocalc** button is next to **Open JSON**. Choose the export file or paste the full share link, then check the import. The review groups measurements read directly, measurements calculated from source coordinates, and BikeCraft defaults. The current project stays open through review and can be replaced only on confirmation. The new project can be saved as BikeCraft JSON and reopened normally.

Both editions decode and convert the source inside Studio's WebAssembly worker. An address without embedded measurements produces a distinct error. A link with a comparison bike imports the main bike and explains that choice in the review. The address and file never go to bikegeocalc or the BikeCraft host. The Online privacy notice's description of project data staying in the browser still applies.

Self-hosted also exposes the review and project through these entry points.

```sh
bikecraft import-bikegeocalc --file bikecalc.txt
bikecraft import-bikegeocalc --link 'FULL_SHARE_URL' --document > project.json
```

The MCP tool `geometry_import_bikegeocalc` takes `kind="file"` with the UTF-8 export text, or `kind="link"` with the full URL. It returns the same review and document as the CLI without `--document`.

## Verified format

On 30 November 2026 three test geometries were entered through the site's interface in headless Chrome. **Save…** downloaded UTF-8 flat JSON as `bikecalc.txt`. The top-level object contains a name, base coordinates and dimensions, and redundant calculated measurements. Lengths and angles use millimetres and degrees. The test exports and captured URLs are in [the fixture directory](../../tests/fixtures/bikegeocalc).

The root page's fragment contains the main bike and, when present, a second record for the comparison bike. Each record starts with the decimal length of the encoded name. The encoded name uses percent-escaped UTF-8 and `+` for spaces. The name is followed by 34 tagged decimal values in order (`a`–`z`, `A`–`H`) and a closing `Z`. The URL stores these base values with up to five decimal places. The JSON path uses the same precision and recomputes redundant dimensions for identical results. Field order is defined in [the converter](../../crates/bikecraft-core/src/bikegeocalc.rs). The captured links were reopened on the site to verify round trips.

The observed JSON contains the 34 base fields in the fragment mapping plus `name` and 20 calculated fields: `bottomBracketDrop`, `bottomBracketHeight`, `bottomBracketToFrontHub`, `chainStayLength`, `handlebarAndHoodsReach`, `headTubeAngle`, `headTubeLength`, `headsetSpacersStack`, `reach`, `saddleTopToBottomBracket`, `seatTubeAngle`, `seatTubeCenterToTop`, `stack`, `stemLength`, `stemToHoodsAngle`, `topTubeCenterToCenter`, `topTubeHorizontal`, `trail`, `wheelBase`, and `wheelRadius`. The latter values serve as independent expectations in the fixture tests.

The site displayed a copyright notice for Anders Torger. No separate licence or terms of use were visible. The fixtures contain test measurements entered for this work. BikeCraft uses its own parser and drawing. [Bike Geometry Calculator](https://www.bikegeocalc.com/)

## Project mapping and limits

- Reach, stack, head and seat angles, head and seat lengths, chainstay, and bottom bracket drop come from measured frame and hub coordinates.
- Fork rake, the lower headset stack and the two top tube joint insets carry over directly. BikeCraft converts the source axial fork length to a straight crown-to-axle distance using the rake. Where the source uses a loaded ground offset, BikeCraft keeps the nominal outside wheel radius and the measured drop.
- Stem length and spacers are reconstructed from the bar clamp and head tube positions. The stem angle is expressed in BikeCraft's positive-up convention. Hoods are mapped to hand contact datums on the generic drop bar.
- A positive source saddle angle points nose-down and is converted to BikeCraft’s positive-up convention. The saddle reference is reconstructed from the rear and top references, length, tilt and front-to-centre distance. Post exposure and rail slide are solved against the imported seat tube angle. Crank length is transferred when present.
- The Road preset supplies missing construction dimensions. The wheel radius is preserved using an assumed rim bead-seat diameter that leaves room for the tire envelope. Unspecified component dimensions use BikeCraft defaults. A frame-only JSON export leaves absent contact components unmounted. BikeCraft's model bounds apply.
