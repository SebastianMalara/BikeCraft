# OpenFrame DL0009: reference asset for catalog study

`openframe-dl0009-v02` is a reviewed **file identity**, not a claim that the component is dimensionally certified or fits a bicycle. The source is the experimental OpenFrame v0.2 prototype by openframe-cc, at commit [`7d0f91432d3b644b24582dff4d7fd32deeaab03f`](https://github.com/openframe-cc/openframe-v0.2-experimental/tree/7d0f91432d3b644b24582dff4d7fd32deeaab03f). Its [assembly STEP](https://github.com/openframe-cc/openframe-v0.2-experimental/blob/7d0f91432d3b644b24582dff4d7fd32deeaab03f/Openframe_frame_only_V0.2.stp) is distributed under the repository's [MIT license](https://github.com/openframe-cc/openframe-v0.2-experimental/blob/7d0f91432d3b644b24582dff4d7fd32deeaab03f/LICENSE). The original license and copyright notice are bundled alongside the extracted STEP and must accompany its redistribution.

The asset is for research and visualization. Frame, axle, hub, drivetrain, fastener and dropout compatibility, manufacturing tolerances, material, strength and riding safety are not established. The assembly contains a named `DL0009` component on the source +Z side and `DL0010` on −Z; the source does not establish a left/drive designation. The mount target `rear_axle_left` is a **nominal BikeCraft study reference**, not a claim of source-side identity or mechanical fit.

## Extraction and provenance

Input assembly SHA-256: `2ec9e2431340821f25cb0f1d8054638dfea440fbd430263e8b240e6e0fc56cc8`. Input MIT notice SHA-256: `30f68063db64f7ef5b550c9b29c52a74e4680e28945c2e97d7f4853841507a07`. FreeCAD 1.1.4 (`4fd3bf320d9566a27e60069fc8387448aaa3a094`) imported the assembly using `Import.insert`, selected the object with `Label == 'DL0009'`, and called `obj.Shape.exportStep` without applying an extra placement or coordinate transformation. The bundled output is `src/bikecraft/data/assets/openframe-dl0009-v02/DL0009-as-assembled.step`, SHA-256 `26465fba92b453523d1657ee933abcee0f24c38146b4bde59b65f7f5793b3519`. STEP declares SI millimetres. Exporter/version differences can produce different bytes; verify the bundled digest rather than assuming every re-extraction is byte-identical.

The `asset.datum` is an explicitly **inferred study datum** in the STEP assembly coordinates, not a datum supplied by the author. Its origin `[497.5, 0, 55.5]` mm lies on the candidate slot axis and the planar face toward the assembly centre. Its basis is X `[-1,0,0]`, Y `[0,0,1]`, Z `[0,1,0]`: it assigns source +Z to BikeCraft +Y/nominal left, source −X forward and source +Y upward. Cylindrical slot faces of radii 10 and 5.25 mm share that axis; the adjoining planes occur at source Z 55.5, 60 and 72 mm. The axis and side mapping require independent review for any actual part.

For local reproduction with the FreeCAD Python runtime and a previously downloaded, hash-checked assembly:

```python
import FreeCAD as App, Import

doc = App.newDocument('OpenFrame')
Import.insert('/absolute/path/Openframe_frame_only_V0.2.stp', doc.Name)
doc.recompute()
parts = [obj for obj in doc.Objects if obj.Label == 'DL0009']
assert len(parts) == 1 and len(parts[0].Shape.Solids) == 1
parts[0].Shape.exportStep('/absolute/path/DL0009-as-assembled.step')
```

FreeCAD measured the named source component as one valid solid at 82,514.5586 mm³, and the extracted file reopened at 82,514.7042 mm³. SolidCraft 0.30.1 reported one closed body, one kernel shell, 46 kernel faces and 82,518.8029 mm³ after import. Its STEP re-export reopened independently in FreeCAD as one valid solid at 82,513.5157 mm³, 0.001264% below the original. FreeCAD optimal bounds of the extracted and re-exported STEP differed by at most about 0.000063 mm. Different bounding methods disagreed on one Y extremum and SolidCraft's reported Z minimum differed from FreeCAD's optimal bound by about 0.083 mm; sampled mesh extrema are not a proof of continuous bounds. These checks support a limited import/export study, not complete geometric equivalence.

## Loading

`bikecraft.catalog_assets.load_bundled_asset('openframe-dl0009-v02')` returns a schema-shaped component dictionary and STEP bytes. Selection is restricted to code-reviewed component IDs; the loader uses no caller-supplied paths or network, checks the pinned SHA-256, validates the declared millimetre unit and rejects unsupported STEP unit contexts. `load_bundled_asset_license` returns the checked MIT notice bytes for inclusion when the asset is redistributed. The verifier checks file identity and declared format, not physical suitability or independent title to rights.
