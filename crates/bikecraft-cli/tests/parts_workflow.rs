use std::{
    fs,
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Command, Output, Stdio},
};

use serde_json::{json, Value};

const BIN: &str = env!("CARGO_BIN_EXE_bikecraft-cli");
const FORK: &str = "user:paper-fork";

fn document() -> Value {
    serde_json::from_str(include_str!(
        "../../../tests/fixtures/core_contract/v1/road.json"
    ))
    .unwrap()
}

fn datasheet_draft() -> Value {
    // Paper Fork Drawing A, page 2: 390 mm direct and 1 1/8 in at the
    // steerer clamp (28.6 mm nominal). Offset is unreadable on the agent's
    // first pass.
    json!({
        "format":"bikecraft.part","format_version":1,"type":"component",
        "status":"ready","revision":15,"updated_on":"2026-01-01","licence":"private",
        "record":{
            "id":"paper-fork","kind":"fork","brand":"Paper Works","name":"Fork Drawing A",
            "source_ids":["drawing-a","clamp-detail"],
            "dimensions_mm":{"axle_to_crown":390,"steerer_upper":28.6},
            "field_sources":{"dimensions_mm.axle_to_crown":["drawing-a"],"dimensions_mm.steerer_upper":["clamp-detail"]},
            "printed":{"dimensions_mm.axle_to_crown":"390 mm","dimensions_mm.steerer_upper":"1 1/8 in"}
        },
        "sources":[
            {"id":"drawing-a","kind":"document","title":"Paper fork","filename":"paper-fork.pdf","page_numbering":"2","official":true,"reviewed_on":"2026-01-01"},
            {"id":"clamp-detail","kind":"document","title":"Clamp detail","filename":"paper-fork.pdf","page_numbering":"3","official":true,"reviewed_on":"2026-01-01"}
        ],
        "private_notes":"Keep this on the bench"
    })
}

fn repair(part: &mut Value) {
    part["record"]["dimensions_mm"]["offset"] = json!(45);
    part["record"]["field_sources"]["dimensions_mm.offset"] = json!(["drawing-a"]);
    part["record"]["printed"]["dimensions_mm.offset"] = json!("45 mm");
}

struct Cli(PathBuf);

impl Cli {
    fn new(path: &Path) -> Self {
        Self(path.join("library"))
    }

    fn command(&self) -> Command {
        let mut command = Command::new(BIN);
        command.arg("--parts-dir").arg(&self.0);
        command
    }

    fn call(&self, args: &[&str], input: Option<&Value>, status: i32) -> Value {
        let mut child = self
            .command()
            .arg("parts")
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        if let Some(input) = input {
            serde_json::to_writer(child.stdin.as_mut().unwrap(), input).unwrap();
        }
        let output = child.wait_with_output().unwrap();
        check_status(&output, status);
        if output.stdout.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&output.stdout).unwrap_or_else(|_| {
                panic!("Expected JSON: {}", String::from_utf8_lossy(&output.stdout))
            })
        }
    }

    fn show(&self) -> Value {
        self.call(&["show", FORK, "--json"], None, 0)
    }

    fn update(&self, part: &Value, revision: &str, status: i32) {
        self.call(
            &["update", FORK, "--revision", revision, "--file", "-"],
            Some(part),
            status,
        );
    }
}

fn check_status(output: &Output, code: i32) {
    assert_eq!(
        output.status.code(),
        Some(code),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

struct Mcp {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

impl Mcp {
    fn new(cli: &Cli) -> Self {
        Self::start(cli, true)
    }

    fn start(cli: &Cli, writable: bool) -> Self {
        let mut command = cli.command();
        command.arg("mcp");
        if writable {
            command.arg("--allow-path").arg(cli.0.parent().unwrap());
        }
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut client = Self {
            input: child.stdin.take().unwrap(),
            output: BufReader::new(child.stdout.take().unwrap()),
            child,
        };
        let hello = client.request(
            "initialize",
            json!({"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"parts tests","version":"1"}}),
        );
        assert_eq!(hello["protocolVersion"], "2025-11-25");
        client.send(json!({"jsonrpc":"2.0","method":"notifications/initialized"}));
        client
    }

    fn send(&mut self, message: Value) {
        writeln!(self.input, "{message}").unwrap();
        self.input.flush().unwrap();
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        self.send(json!({"jsonrpc":"2.0","id":1,"method":method,"params":params}));
        let mut response = String::new();
        self.output.read_line(&mut response).unwrap();
        let response: Value = serde_json::from_str(&response).unwrap();
        assert_eq!(response["id"], 1);
        assert!(response["error"].is_null(), "{response}");
        response["result"].clone()
    }

    fn call(&mut self, name: &str, arguments: Value, error: bool) -> Value {
        let result = self.request("tools/call", json!({"name":name,"arguments":arguments}));
        assert_eq!(result["isError"], error, "{name}: {result}");
        let text = result["content"][0]["text"].as_str().unwrap();
        if error {
            json!(text)
        } else {
            serde_json::from_str(text).unwrap()
        }
    }
}

impl Drop for Mcp {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn checks(info: &Value) -> Vec<String> {
    let mut checks = Vec::new();
    for group in info["review"]["groups"].as_array().unwrap() {
        checks.extend(group["check"].as_str().map(str::to_owned));
        checks.extend(
            group["fields"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|row| row["check"].as_str())
                .map(str::to_owned),
        );
    }
    checks.extend(
        info["review"]["conflicts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["check"].as_str().unwrap().to_owned()),
    );
    checks
}

fn confirm(cli: &Cli, revision: &str, tokens: &[String], status: i32) {
    let mut args = vec!["confirm", FORK, "--json", "--revision", revision];
    for check in tokens {
        args.extend(["--check", check.as_str()]);
    }
    cli.call(&args, None, status);
}

fn review(cli: &Cli) -> Value {
    cli.call(&["show", FORK, "--json", "--review"], None, 0)
}

#[test]
fn datasheet_draft_can_be_repaired_and_reviewed_by_evidence() {
    let temp = tempfile::tempdir().unwrap();
    let cli = Cli::new(temp.path());
    let mut mcp = Mcp::new(&cli);
    let response = mcp.call(
        "parts_draft_create",
        json!({"part":datasheet_draft()}),
        false,
    );
    assert_eq!(response["revision"], 1);
    let drafts = cli.call(
        &["list", "--status", "draft", "--query", "drawing", "--json"],
        None,
        0,
    );
    assert_eq!(drafts[0]["ref"], FORK);
    assert_eq!(
        cli.call(&["list", "--status", "ready", "--json"], None, 0),
        json!([])
    );
    let blocked = cli.call(&["confirm", FORK, "--json"], None, 1);
    assert!(blocked["validation"]["errors"]
        .as_array()
        .unwrap()
        .iter()
        .any(|issue| issue["code"] == "missing_field"
            && issue["path"] == "/record/dimensions_mm/offset"));

    let mut part = cli.show();
    repair(&mut part);
    part["record"]["conflicts"] =
        json!([{"field":"dimensions_mm.offset","message":"The first proof said 44 mm."}]);
    cli.update(&part, "1", 0);
    let first = review(&cli);
    assert_eq!(first["validation"]["valid"], true);
    let clamp = first["review"]["groups"]
        .as_array()
        .unwrap()
        .iter()
        .find(|group| group["sources"][0]["id"] == "clamp-detail")
        .unwrap();
    assert_eq!(clamp["sources"][0]["source"]["page_numbering"], "3");
    assert_eq!(clamp["fields"][0]["printed"], "1 1/8 in");
    assert_eq!(clamp["fields"][0]["parsed_mm"], 28.575);
    let old_clamp = clamp["fields"][0]["check"].as_str().unwrap().to_owned();
    let before = checks(&first);
    assert!(before.len() >= 4);
    confirm(&cli, "2", &before[1..], 1);

    part["sources"][0]["page_numbering"] = json!("2 revised");
    cli.update(&part, "2", 0);
    confirm(&cli, "3", &before, 1);
    let current = checks(&review(&cli));
    assert_ne!(before, current);
    assert!(current.contains(&old_clamp));
    assert_eq!(cli.show()["status"], "draft");
    confirm(&cli, "3", &current, 0);
    assert_eq!(cli.show()["status"], "ready");
    assert_eq!(cli.show()["revision"], 4);
}

#[test]
fn cli_and_stdio_mcp_share_validation_proposals_and_revision_checks() {
    let temp = tempfile::tempdir().unwrap();
    let cli = Cli::new(temp.path());
    let mut mcp = Mcp::new(&cli);
    let mut part = datasheet_draft();
    repair(&mut part);
    cli.call(&["new", "--kind", "fork", "--file", "-"], Some(&part), 0);
    let mut part = cli.show();
    let original = part.clone();
    part["record"]["name"] = json!("Revised drawing");
    cli.update(&part, "1", 0);
    let saved = cli.show();
    let stale = mcp.call(
        "parts_draft_update",
        json!({"ref":FORK,"revision":1,"part":original}),
        true,
    );
    assert!(stale.as_str().unwrap().contains("revision"));
    cli.update(&original, "1", 3);
    assert_eq!(cli.show(), saved);

    let cli_validation = cli.call(&["validate", FORK, "--json"], None, 1);
    assert_eq!(
        cli_validation,
        mcp.call("parts_validate", json!({"ref":FORK}), false)
    );
    confirm(&cli, "2", &checks(&review(&cli)), 0);
    let cli_validation = cli.call(&["validate", FORK, "--json"], None, 0);
    assert_eq!(
        cli_validation,
        mcp.call("parts_validate", json!({"ref":FORK}), false)
    );

    let tube: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/parts/v1/tube-datasheet.bcpart.json"
    ))
    .unwrap();
    cli.call(&["import", "-"], Some(&tube), 0);
    let doc = document();
    for (reference, slot) in [
        (FORK, "fork"),
        ("catalog:SLFG11600", "top_tube"),
        ("user:acme-tt-286-08-05-08-x7p4", "top_tube"),
    ] {
        let request = json!({"ref":reference,"document":doc,"slot":slot});
        let proposal = cli.call(&["apply", "-", reference, slot], Some(&doc), 0);
        assert_eq!(proposal, mcp.call("part_apply", request, false));
        assert!(!proposal["changes"].as_array().unwrap().is_empty());
        if let Some(pin) = proposal["pin"].as_str() {
            let frame = proposal["document"]
                .get("frame")
                .unwrap_or(&proposal["document"]);
            let geometry = &frame["geometry"];
            assert!(geometry["parts_used"][pin]["part"]
                .get("private_notes")
                .is_none());
            if reference == FORK {
                assert_eq!(geometry["fork_length"].as_f64(), Some(390.0));
            } else {
                assert_eq!(geometry[slot]["code"], pin);
                assert_eq!(geometry[slot]["revision"], 1);
            }
            mcp.call("frame_solve", json!({"spec":geometry}), false);
        } else {
            assert!(reference.starts_with("catalog:"));
        }
    }
}

#[test]
fn mcp_can_transfer_but_only_humans_can_promote_replace_ready_or_delete() {
    let temp = tempfile::tempdir().unwrap();
    let cli = Cli::new(temp.path());
    let mut mcp = Mcp::new(&cli);
    let mut part = datasheet_draft();
    repair(&mut part);
    let created = mcp.call("parts_draft_create", json!({"part":part}), false);
    assert_eq!(created["status"], "draft");
    assert_eq!(
        mcp.call("parts_list", json!({"status":"ready"}), false),
        json!([])
    );
    mcp.call(
        "part_apply",
        json!({"ref":FORK,"document":document(),"slot":"fork"}),
        true,
    );

    let share = mcp.call("parts_export", json!({"refs":[FORK]}), false);
    assert!(share["bundle"]["parts"][0]["private_notes"].is_null());
    let copied = Cli(temp.path().join("second-library"));
    copied.call(&["import", "-"], Some(&share["bundle"]), 0);
    assert_eq!(copied.show()["status"], "draft");
    confirm(&cli, "1", &checks(&review(&cli)), 0);
    let ready = cli.show();

    part["record"]["name"] = json!("Different imported record");
    part["declaration"] = json!({"text_version":"1","accepted_on":"2026-01-01"});
    let bundle = json!({"format":"bikecraft.parts-bundle","format_version":1,"purpose":"share","parts":[part]});
    let args = json!({"bundle":bundle,"on_conflict":"replace"});
    let preview = mcp.call("parts_import_preview", args.clone(), false);
    assert_eq!(preview["entries"][0]["local"]["status"], "ready");
    assert_eq!(preview["entries"][0]["action"], "conflict");
    mcp.call("parts_import", args, true);
    mcp.call(
        "parts_draft_update",
        json!({"ref":FORK,"revision":2,"part":part}),
        true,
    );
    mcp.call(
        "parts_import",
        json!({"bundle":bundle,"on_conflict":"both"}),
        false,
    );
    assert_eq!(cli.show(), ready);
    let imported = mcp.call("parts_get", json!({"ref":"user:paper-fork-2"}), false);
    assert_eq!(imported["status"], "draft");
    assert!(imported["declaration"].is_null());

    for tool in [
        "parts_confirm",
        "parts_delete",
        "parts_accept_declaration",
        "parts_publish",
        "parts_submit",
    ] {
        mcp.call(tool, json!({"ref":FORK}), true);
    }
    mcp.call(
        "parts_export",
        json!({"refs":[FORK],"purpose":"contribution","declaration":{}}),
        true,
    );
    let unsigned = mcp.call(
        "parts_export",
        json!({"refs":[FORK],"purpose":"contribution"}),
        false,
    );
    assert!(unsigned["bundle"]["declaration"].is_null());
    assert!(unsigned["bundle"]["parts"][0]["declaration"].is_null());
    mcp.call("parts_get", json!({"ref":"user:../../outside"}), true);
    mcp.call("parts_import", json!({"path":"/tmp/parts.json"}), true);

    assert_eq!(cli.show(), ready);
    cli.call(&["delete", FORK, "--revision", "2"], None, 0);
    assert!(cli.0.join(".deleted/paper-fork@2.bcpart.json").is_file());
    cli.call(&["new", "--kind", "fork", "--file", "-"], Some(&part), 0);
    assert_eq!(cli.show()["revision"], 3);
}

#[test]
fn keeping_both_parts_shortens_a_long_id_to_fit_the_library() {
    let temp = tempfile::tempdir().unwrap();
    let cli = Cli::new(temp.path());
    let id = "f".repeat(75);
    let mut part = datasheet_draft();
    repair(&mut part);
    part["record"]["id"] = json!(id);
    let bundle = |part: &Value| json!({"format":"bikecraft.parts-bundle","format_version":1,"purpose":"share","parts":[part]});
    cli.call(&["import", "-"], Some(&bundle(&part)), 0);
    part["record"]["name"] = json!("Different imported record");
    cli.call(
        &["import", "-", "--on-conflict", "both"],
        Some(&bundle(&part)),
        0,
    );
    let copy = format!("user:{}-2", "f".repeat(73));
    assert_eq!(
        cli.call(&["show", &copy, "--json"], None, 0)["record"]["name"],
        "Different imported record"
    );
    // The library still opens: no import journal was left behind.
    assert!(!cli.0.join(".import-pending.json").exists());
    cli.call(&["show", &format!("user:{id}"), "--json"], None, 0);
}

#[test]
fn import_previews_are_read_only_and_a_pending_batch_recovers() {
    let temp = tempfile::tempdir().unwrap();
    let cli = Cli::new(temp.path());
    let mut part = datasheet_draft();
    repair(&mut part);
    cli.call(&["new", "--kind", "fork", "--file", "-"], Some(&part), 0);
    let initial = cli.show();
    let mut replacement = initial.clone();
    replacement["record"]["name"] = json!("Imported revision");
    let mut extra = replacement.clone();
    extra["record"]["id"] = json!("new-fork");
    let broken = json!({"format":"bikecraft.part","format_version":9});
    let bundle = json!({"format":"bikecraft.parts-bundle","format_version":1,
        "purpose":"share","parts":[replacement,extra,broken]});
    let preview = cli.call(
        &[
            "import",
            "-",
            "--on-conflict",
            "replace",
            "--skip-invalid",
            "--dry-run",
        ],
        Some(&bundle),
        0,
    );
    assert_eq!(preview["entries"][0]["action"], "replace");
    assert_eq!(preview["entries"][1]["action"], "add");
    assert_eq!(preview["entries"][2]["action"], "invalid");
    cli.call(
        &["import", "-", "--on-conflict", "replace"],
        Some(&bundle),
        1,
    );
    assert_eq!(initial, cli.show());
    assert!(!cli.0.join("new-fork.bcpart.json").exists());

    // Reproduce a process stopped after publishing the journal and the first
    // of two records. No newer revision is allocated during replay.
    fs::write(cli.0.join("new-fork.bcpart.json"), extra.to_string()).unwrap();
    replacement["revision"] = json!(2);
    let journal = cli.0.join(".import-pending.json");
    fs::write(
        &journal,
        json!({"new-fork":extra,"paper-fork":replacement}).to_string(),
    )
    .unwrap();
    assert_eq!(cli.show(), replacement);
    assert!(!journal.exists());
    let archived = fs::read_to_string(cli.0.join(".deleted/paper-fork@1.bcpart.json")).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&archived).unwrap(), initial);
}

#[test]
fn cli_and_mcp_enforce_revised_part_rules() {
    let temp = tempfile::tempdir().unwrap();
    let cli = Cli::new(temp.path());
    let mut mcp = Mcp::new(&cli);
    let mut tube: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/parts/v1/tube-datasheet.bcpart.json"
    ))
    .unwrap();
    let part_ref = "user:acme-tt-286-08-05-08-x7p4";
    tube["record"]["material"] = json!("Titanium 3Al-2.5V");
    tube["sources"].as_array_mut().unwrap().push(json!({
        "id":"survey","kind":"measurement","title":"Wall survey","reviewed_on":"2026-01-01",
        "measurement":{"instrument":"Ultrasonic thickness gauge","method":"Centre wall survey",
            "resolution_mm":0.01,"uncertainty_mm":0.02,"covers":["thickness.1"]}
    }));
    tube["record"]["field_sources"]["thickness.1"] = json!(["survey"]);

    let mut malformed = tube.clone();
    malformed["sources"][1]["measurement"]["covers"] = json!("thickness.1");
    let report = cli.call(
        &["validate", "-", "--profile", "draft", "--json"],
        Some(&malformed),
        1,
    );
    assert_eq!(
        report,
        mcp.call(
            "parts_validate",
            json!({"part":malformed,"profile":"draft"}),
            false
        )
    );
    assert!(report["errors"]
        .as_array()
        .unwrap()
        .iter()
        .any(|issue| issue["code"] == "invalid_type"
            && issue["path"] == "/sources/1/measurement/covers"));
    malformed["sources"][1]["measurement"]["covers"] = json!(["thickness.99"]);
    for (profile, key, status) in [("draft", "warnings", 0), ("local", "errors", 1)] {
        let report = cli.call(
            &["validate", "-", "--profile", profile, "--json"],
            Some(&malformed),
            status,
        );
        assert_eq!(
            report,
            mcp.call(
                "parts_validate",
                json!({"part":malformed,"profile":profile}),
                false
            )
        );
        assert!(report[key]
            .as_array()
            .unwrap()
            .iter()
            .any(|issue| issue["code"] == "unknown_path"
                && issue["path"] == "/sources/1/measurement/covers/0"));
    }
    malformed["sources"][1]["measurement"]["covers"] = json!(["thickness.1"]);
    malformed["sources"][0]["url"] = json!("file:///tmp/synthetic-tube.pdf");
    let rejected = mcp.call("parts_draft_create", json!({"part":malformed}), true);
    assert!(rejected.as_str().unwrap().contains("/sources/0/url"));
    assert_eq!(cli.call(&["list", "--json"], None, 0), json!([]));

    cli.call(&["import", "-"], Some(&tube), 0);
    let review = cli.call(&["show", part_ref, "--json", "--review"], None, 0);
    let groups = review["review"]["groups"].as_array().unwrap();
    assert!(groups
        .iter()
        .flat_map(|group| group["sources"].as_array().unwrap())
        .any(|source| source["source"]["measurement"]["covers"] == json!(["thickness.1"])));
    assert!(groups
        .iter()
        .flat_map(|group| group["fields"].as_array().unwrap())
        .any(|row| row["field"] == "material"
            && row["material_family"] == "titanium"
            && row["check"].is_string()));

    let original = document();
    let apply = |cli: &Cli| cli.call(&["apply", "-", part_ref, "top_tube"], Some(&original), 0);
    let first = apply(&cli);
    tube["record"]["material"] = json!("Steel 4130");
    cli.call(&["import", "-", "--on-conflict", "replace"], Some(&tube), 0);
    let second = apply(&cli);
    assert_ne!(first["pin"], second["pin"]);
    for (proposal, material, revision) in
        [(first, "Titanium 3Al-2.5V", 1), (second, "Steel 4130", 2)]
    {
        let pin = proposal["pin"].as_str().unwrap();
        let geometry = &proposal["document"]["geometry"];
        assert_eq!(geometry["top_tube"]["code"], pin);
        assert_eq!(geometry["top_tube"]["revision"], revision);
        assert_eq!(
            geometry["parts_used"][pin]["part"]["record"]["material"],
            material
        );
        let solved = mcp.call("frame_solve", json!({"spec":geometry}), false);
        assert_eq!(solved["tubes"]["top_tube"]["stock"]["code"], pin);
    }

    let proposal = apply(&cli);
    let pin = proposal["pin"].as_str().unwrap();
    assert!(pin.len() > 80);
    let workshop = mcp.call(
        "frame_workshop",
        json!({
            "document":proposal["document"], "stock":{"kerf_mm":2.5,"pieces":[
                {"spec":pin,"length_mm":700,"quantity":1,"location":"Rack A"}
            ]}
        }),
        false,
    );
    assert!(workshop["stock_plan"]["pieces"]
        .as_array()
        .unwrap()
        .iter()
        .any(|bar| bar["source"] == "hand"
            && bar["spec"] == pin
            && bar["cuts"]
                .as_array()
                .unwrap()
                .iter()
                .any(|cut| cut["member"] == "top_tube")));

    let station =
        |s| json!({"s_mm":s,"kind":"round","width_mm":31.8,"height_mm":31.8,"wall_mm":0.9});
    let mut custom = original;
    custom["geometry"]["tube_overrides"] = json!({"top_tube":{
        "source":"Synthetic drawing","stock_length_mm":1000,"stations":[station(0),station(1000)]
    }});
    let path = temp.path().join("custom.json");
    fs::write(&path, custom.to_string()).unwrap();
    let output = cli
        .command()
        .args(["parts", "apply"])
        .arg(path)
        .args([part_ref, "top_tube"])
        .output()
        .unwrap();
    check_status(&output, 1);
    let refusal = String::from_utf8_lossy(&output.stderr);
    assert!(refusal.contains("custom profile"), "{refusal}");
    assert_eq!(
        mcp.call(
            "part_apply",
            json!({"document":custom,"ref":part_ref,"slot":"top_tube"}),
            true
        ),
        refusal.trim()
    );
}

#[test]
fn pinned_presets_require_their_link_and_copy_over_mcp() {
    let temp = tempfile::tempdir().unwrap();
    let cli = Cli::new(temp.path());
    let mut mcp = Mcp::new(&cli);
    let mut fork = datasheet_draft();
    repair(&mut fork);
    cli.call(&["import", "-"], Some(&fork), 0);
    let base = document();
    let proposal = mcp.call(
        "part_apply",
        json!({"document":base,"ref":FORK,"slot":"fork"}),
        false,
    );
    let pinned = &proposal["document"];
    let snapshot = &pinned["component_presets"]["fork"];
    let pin = proposal["pin"].as_str().unwrap();
    let copy = &pinned["frame"]["geometry"]["parts_used"][pin]["part"];
    assert_eq!(snapshot["part"]["origin"], "user");
    assert_eq!(snapshot["part"]["revision"], copy["revision"]);
    assert!(pin.ends_with(snapshot["part"]["digest"].as_str().unwrap()));

    let mut without_link = pinned.clone();
    without_link["component_presets"]["fork"]
        .as_object_mut()
        .unwrap()
        .remove("part");
    mcp.call("assembly_solve", json!({"document":without_link}), true);
    let catalog_apply = |mcp: &mut Mcp, document: &Value| {
        mcp.call(
            "core_execute",
            json!({
                "request":{"contract_version":1,"operation":"component.catalog_apply",
                    "payload":{"document":document,"slot":"fork","snapshot":snapshot}}
            }),
            false,
        )
    };
    let refused = catalog_apply(&mut mcp, &base);
    assert_eq!(refused["ok"], false);
    assert_eq!(refused["errors"][0]["path"], "/payload/snapshot");
    let accepted = catalog_apply(&mut mcp, pinned);
    assert_eq!(accepted["ok"], true, "{accepted}");
    mcp.call(
        "assembly_solve",
        json!({"document":accepted["result"]["document"]}),
        false,
    );
}

#[test]
fn catalog_tubes_refuse_custom_profiles_and_omitted_slots() {
    let temp = tempfile::tempdir().unwrap();
    let cli = Cli::new(temp.path());
    let mut mcp = Mcp::new(&cli);
    let station =
        |s| json!({"s_mm":s,"kind":"round","width_mm":31.8,"height_mm":31.8,"wall_mm":0.9});
    let mut custom = document();
    custom["geometry"]["tube_overrides"] = json!({"top_tube":{
        "source":"Synthetic drawing","stock_length_mm":1000,"stations":[station(0),station(1000)]
    }});
    let mut omitted = document();
    omitted["geometry"]["topology"] = json!({"omit_top_tube":true});
    for (doc, expected) in [(custom, "custom profile"), (omitted, "no top_tube")] {
        let path = temp.path().join("frame.json");
        fs::write(&path, doc.to_string()).unwrap();
        let output = cli
            .command()
            .args(["parts", "apply"])
            .arg(path)
            .args(["catalog:SLFG11600", "top_tube"])
            .output()
            .unwrap();
        check_status(&output, 1);
        let refusal = String::from_utf8_lossy(&output.stderr);
        assert!(refusal.contains(expected), "{refusal}");
        assert_eq!(
            mcp.call(
                "part_apply",
                json!({"document":doc,"ref":"catalog:SLFG11600","slot":"top_tube"}),
                true
            ),
            refusal.trim()
        );
    }
}

#[test]
fn corrupt_part_is_reported_without_hiding_healthy_parts() {
    let temp = tempfile::tempdir().unwrap();
    let cli = Cli::new(temp.path());
    cli.call(
        &["new", "--kind", "fork", "--file", "-"],
        Some(&datasheet_draft()),
        0,
    );
    let before = cli.show();
    let name = "broken-fork.bcpart.json";
    let path = cli.0.join(name);
    let corrupt = b"{not json";
    fs::write(&path, corrupt).unwrap();

    let listed = cli
        .command()
        .args(["parts", "list", "--json"])
        .output()
        .unwrap();
    check_status(&listed, 0);
    let rows: Value = serde_json::from_slice(&listed.stdout).unwrap();
    assert_eq!(rows.as_array().unwrap().len(), 1);
    assert_eq!(rows[0]["ref"], FORK);
    let warning = String::from_utf8_lossy(&listed.stderr);
    assert!(warning.contains(name), "{warning}");
    assert!(
        !warning.contains(temp.path().to_str().unwrap()),
        "{warning}"
    );
    assert_eq!(cli.show(), before);
    for args in [
        &["parts", "show", "user:broken-fork", "--json"][..],
        &["parts", "new", "--kind", "fork", "--id", "broken-fork"][..],
        &["parts", "delete", "user:broken-fork"][..],
    ] {
        let error = cli.command().args(args).output().unwrap();
        check_status(&error, 2);
        assert!(String::from_utf8_lossy(&error.stderr).contains(name));
    }

    let mut replacement = before;
    replacement["record"]["id"] = json!("broken-fork");
    cli.call(
        &["import", "-", "--on-conflict", "replace", "--dry-run"],
        Some(&replacement),
        2,
    );
    cli.call(
        &["import", "-", "--on-conflict", "replace"],
        Some(&replacement),
        2,
    );
    assert_eq!(fs::read(path).unwrap(), corrupt);
    assert!(!cli.0.join(".import-pending.json").exists());

    let mut mcp = Mcp::new(&cli);
    assert_eq!(mcp.call("parts_list", json!({}), false), rows);
    let error = mcp.call("parts_get", json!({"ref":"user:broken-fork"}), true);
    let error = error.as_str().unwrap();
    assert!(error.contains(name));
    assert!(!error.contains(temp.path().to_str().unwrap()));
}

#[test]
fn slider_search_apply_move_solve_and_rejection_match_over_stdio() {
    let temp = tempfile::tempdir().unwrap();
    let cli = Cli::new(temp.path());
    let mut mcp = Mcp::new(&cli);
    let mut both = |name: &str, input: Value, error: bool| {
        let path = temp.path().join("args.json");
        fs::write(&path, input.to_string()).unwrap();
        let out = cli
            .command()
            .args(["call", name])
            .arg(path)
            .output()
            .unwrap();
        let result = mcp.call(name, input, error);
        if error {
            assert!(!out.status.success());
            let text = String::from_utf8_lossy(&out.stderr);
            assert!(text.contains(result.as_str().unwrap()), "{text}: {result}");
        } else {
            check_status(&out, 0);
            let cli_result: Value = serde_json::from_slice(&out.stdout).unwrap();
            assert_eq!(cli_result, result);
        }
        result
    };
    let sliders = both(
        "catalog_search",
        json!({"kind":"dropout","interface":"horizontal"}),
        false,
    );
    assert_eq!(sliders["records"].as_array().unwrap().len(), 19);
    let frame = both(
        "project_rear_triangle",
        json!({"document":document()}),
        false,
    )["document"]
        .take();
    let proposal = |part: &str| json!({"ref":format!("catalog:{part}"),"slot":"rear_dropout","document":frame});
    let refusal = both("part_apply", proposal("seido-bt-dh-022"), true);
    assert!(refusal.as_str().unwrap().contains("Missing travel"));
    let mounted = both("part_apply", proposal("pmw-ds1004-dr4009-dr4006"), false);
    assert!(!mounted["warnings"].as_array().unwrap().is_empty());
    let mut rear = mounted["document"]["frame"]["geometry"]["rear_triangle"].clone();
    assert_eq!(rear["dropouts"]["slider_min_mm"], -10.16);
    rear["dropouts"]["slider_position_mm"] = json!(10.16);
    let moved = both(
        "project_geometry",
        json!({"document":mounted["document"],"changes":{"rear_triangle":rear}}),
        false,
    );
    let solved = both(
        "assembly_solve",
        json!({"document":moved["document"]}),
        false,
    );
    let d = &solved["geometry"]["rear_triangle"]["dropouts"];
    assert_eq!(d["slider_position_mm"], 10.16);
    assert_eq!(
        d["binding"]["field_sources"]["dimensions_mm.travel"],
        json!(["slider-p1"])
    );
    assert_eq!(
        d["binding"]["unofficial_values"]["dimensions_mm.tab_thickness"]["value"],
        5
    );
}

#[test]
fn mcp_parts_are_read_only_without_an_allowed_root() {
    let dir = tempfile::tempdir().unwrap();
    let cli = Cli::new(dir.path());
    fs::create_dir(&cli.0).unwrap();
    let mut mcp = Mcp::start(&cli, false);
    let refused = mcp.call(
        "parts_draft_create",
        json!({"part": datasheet_draft()}),
        true,
    );
    assert!(refused.as_str().unwrap().contains("--allow-path"));
    mcp.call("parts_list", json!({}), false);
    assert!(fs::read_dir(&cli.0).unwrap().next().is_none());
}
