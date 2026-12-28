# Driving BikeCraft over MCP

Start `bikecraft-cli mcp` as a stdio subprocess. Use the absolute executable
path from the installed BikeCraft package or source build. Initialize the
session and call `tools/list` for current names and argument schemas. The
subprocess uses stdout for MCP messages and stderr for diagnostics.

## Start and edit a project

- Use `project_presets` to find starter geometries and `project_new` to create
  a versioned project. For an existing project, read its JSON and use
  `spec_normalize` to validate it before editing.
- Use `project_geometry` to propose dimensional edits and `frame_solve` to
  resolve the frame. Use `assembly_solve` for fitted components. Call
  `spec_compare` to review two revisions.
- Use millimetres and degrees. Follow the tool's field definitions and
  preserve source references, assumptions and locked dimensions. Check
  warnings and clearance limits before using the results in the workshop.
- Keep the project document as the working copy. When a tool returns a
  proposed `document`, review the changes and save that document explicitly.

## Drawings and parts

- Use `frame_draw` or `assembly_draw` for views and `frame_workshop` for
  tube, cut and fixture reports. Read the tool's result to see whether it
  returns drawing data, an encoded export or a report.
- Use `parts_kinds`, `parts_list` and `parts_get` to inspect the local
  parts library. Validate new records and use drafts to record unresolved
  sources or measurements. Review the document and warnings returned by
  `part_apply` before saving a project.
- Check `tools/list` before invoking a CAD build or an import. The
  development checkout's `bikecraft-mcp` server still provides tools
  such as `frame_build`, `freecad_step` and `geometry_import_csv`.

## Files and paths

- Use absolute paths in client launch settings. The client can start the
  server from its own working directory.
- Pass project JSON and other documents through the tool arguments described
  by `tools/list`. Save returned documents and exports to explicit paths.
  For terminal commands that take files, use absolute paths or run from the
  directory that holds the inputs.
- To select a parts library, launch with
  `bikecraft-cli --parts-dir /absolute/path/to/Parts mcp`.
  `BIKECRAFT_PARTS_DIR` is the next choice and `~/Documents/BikeCraft/Parts`
  is the default.
