//! The server over the protocol, spoken by hand.
//!
//! A real Path of Building sits behind the server, and the test is its client:
//! it writes JSON-RPC lines into a pipe and reads the answers, which is all an
//! MCP client does.

// NOTE: cargo always builds this file as a test, and the attribute tells clippy
// that everything in it, helpers included, may unwrap and index like a test
#![cfg(test)]

use mcp_poe_2::code::encode;
use mcp_poe_2::engine::Engine;
use mcp_poe_2::ninja::Ninja;
use mcp_poe_2::refs::Builds;
use mcp_poe_2::server::McpPoe2;
use mcp_poe_2::settings::Settings;
use mcp_poe_2::source::Source;
use rmcp::ServiceExt;
use serde_json::{Value, json};
use tokio::io::{
  AsyncBufReadExt, AsyncWriteExt, BufReader, DuplexStream, ReadHalf, WriteHalf,
};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const SPARK: &str = include_str!("fixtures/spark.xml");

// NOTE: the folder cargo gives integration tests to write in, which is inside
// the project and not in a temporary folder of the machine
const WORKSHOP: &str = env!("CARGO_TARGET_TMPDIR");

// NOTE: the pages are this short so that the test has more than one
const PAGE_SIZE: usize = 2;

struct Client {
  lines: tokio::io::Lines<BufReader<ReadHalf<DuplexStream>>>,
  writer: WriteHalf<DuplexStream>,
  next_id: u64,
  market: String,
}

#[tokio::test]
async fn the_tools_work_over_the_protocol() {
  let mut client = start().await;
  let spark = keep("spark.txt", &encode(SPARK).unwrap());

  let initialized = client
    .request(
      "initialize",
      json!({
        "protocolVersion": "2025-06-18",
        "capabilities": {},
        "clientInfo": { "name": "test", "version": "0" },
      }),
    )
    .await;
  assert_eq!(initialized["result"]["serverInfo"]["name"], "mcp-poe-2");
  let instructions = initialized["result"]["instructions"].as_str().unwrap();
  assert!(
    instructions.contains("Path of Building 0."),
    "{instructions}"
  );
  client.notify("notifications/initialized").await;

  let listed = client.request("tools/list", json!({})).await;
  let mut names = listed["result"]["tools"]
    .as_array()
    .unwrap()
    .iter()
    .map(|tool| tool["name"].as_str().unwrap().to_string())
    .collect::<Vec<_>>();
  names.sort();
  assert_eq!(
    names,
    [
      "calc", "compare", "cost", "inspect", "lookup", "modify", "new",
      "optimize", "prices", "report"
    ]
  );

  inspects_builds(&mut client, &spark).await;
  calculates_a_build(&mut client, &spark).await;
  changes_a_build_and_compares_it(&mut client, &spark).await;
  reports_on_nodes_in_pages(&mut client, &spark).await;
  reads_a_link(&mut client).await;
  searches_and_prices(&mut client).await;
  looks_up_the_rest(&mut client).await;
  prices_a_whole_build(&mut client, &spark).await;
  changes_groups_and_runes_over_the_protocol(&mut client, &spark).await;
  starts_a_build(&mut client).await;
  reads_the_damage_of_a_skill(&mut client, &spark).await;
  suggests_better_changes(&mut client, &spark).await;
}

async fn suggests_better_changes(client: &mut Client, spark: &str) {
  // NOTE: Spark has no supports and its tree has nothing to move, so a search
  // for those has nothing to say, and says so
  let nothing = client
    .call(
      "optimize",
      json!({
        "build": spark,
        "maximize": "TotalDPS",
        "constraints": [{ "stat": "Life", "at_least": 1 }],
      }),
    )
    .await;
  let result = &nothing["result"]["structuredContent"];
  assert_eq!(result["stopped"], "nothing_better", "{nothing}");
  assert_eq!(result["changes"].as_array().unwrap().len(), 0);
  assert_eq!(result["constraints"][0]["constraint"]["stat"], "Life");
  assert!(result["before"].as_f64().unwrap() > 0.0);
  assert!(
    result["warnings"]
      .to_string()
      .contains("Nothing that was tried")
  );

  // NOTE: the suggestions are changes that `modify` takes as they are, and
  // nothing is written
  let found = client
    .call(
      "optimize",
      json!({
        "build": spark,
        "maximize": "TotalDPS",
        "change": ["uniques"],
        "slots": ["Weapon 1"],
      }),
    )
    .await;
  let result = &found["result"]["structuredContent"];
  assert!(
    result["after"].as_f64() > result["before"].as_f64(),
    "{found}"
  );
  let changes = result["changes"].clone();
  assert_eq!(changes[0]["change"], "set_item");
  assert_eq!(result["steps"]["items"][0]["kind"], "uniques");
  assert_eq!(result["steps"]["page_size"], PAGE_SIZE);
  let out = format!("file://{WORKSHOP}/optimized.txt");
  let made = client
    .call(
      "modify",
      json!({ "build": spark, "changes": changes, "out": out }),
    )
    .await;
  assert!(
    made["result"]["structuredContent"]["made"].is_array(),
    "{made}"
  );

  let refused = client
    .call(
      "optimize",
      json!({
        "build": spark,
        "maximize": "TotalDPS",
        "constraints": [{ "stat": "Life", "at_least": 100000 }],
      }),
    )
    .await;
  let message = refused["error"]["message"].as_str().unwrap();
  assert!(message.contains("already breaks Life"), "{message}");
}

async fn inspects_builds(client: &mut Client, spark: &str) {
  let overview = client.call("inspect", json!({ "build": spark })).await;
  let result = &overview["result"]["structuredContent"];
  assert_eq!(result["summary"]["class"], "Ranger");
  assert_eq!(result["problems"], json!([]));
  assert!(result.get("items").is_none());

  let items = client
    .call("inspect", json!({ "build": spark, "section": "items" }))
    .await;
  let result = &items["result"]["structuredContent"];
  assert!(result["items"]["items"][0]["slot"].is_string());
  assert!(result["items"]["total"].as_u64().unwrap() > 2);
  assert!(result["items"]["pages"].as_u64().unwrap() > 1);
  assert_eq!(result["items"]["page"], 1);
  assert_eq!(result["items"]["page_size"], PAGE_SIZE);

  let broken = keep("broken.txt", "nonsense");
  let answer = client.call("inspect", json!({ "build": broken })).await;
  let result = &answer["result"]["structuredContent"];
  assert_eq!(result["summary"], Value::Null);
  assert!(result["problems"][0].as_str().unwrap().contains("zlib"));

  let nowhere = client
    .call("inspect", json!({ "build": "file:///nowhere/build.txt" }))
    .await;
  assert!(
    nowhere["error"]["message"]
      .as_str()
      .unwrap()
      .contains("could not find")
  );
}

async fn calculates_a_build(client: &mut Client, spark: &str) {
  let calculated = client.call("calc", json!({ "build": spark })).await;
  let result = &calculated["result"]["structuredContent"];
  assert_eq!(result["summary"]["main_skill"], "Spark");
  assert!(result["stats"]["CombinedDPS"].as_f64().unwrap() > 0.0);
  // NOTE: PoB says the character cannot pay for the skill, which is its own
  // warning and not mcp-poe-2's
  let warnings = result["warnings"].to_string();
  assert!(warnings.contains("enough Mana"), "{warnings}");

  let refused = client.call("calc", json!({ "build": "nonsense" })).await;
  assert!(
    refused["error"]["message"]
      .as_str()
      .unwrap()
      .contains("not a build ref")
  );
}

async fn changes_a_build_and_compares_it(client: &mut Client, spark: &str) {
  let weaker = format!("file://{WORKSHOP}/weaker.txt");
  let modified = client
    .call(
      "modify",
      json!({
        "build": spark,
        "out": weaker,
        "changes": [
          { "change": "set_gem", "group": 1, "gem": "Spark", "level": 1 }
        ],
      }),
    )
    .await;
  let result = &modified["result"]["structuredContent"];
  assert_eq!(result["written_to"], weaker.as_str());
  assert!(result["made"][0].as_str().unwrap().contains("Spark"));
  assert!(result["changes"]["items"][0]["delta"].as_f64().unwrap() < 0.0);

  let compared = client
    .call("compare", json!({ "before": spark, "after": weaker }))
    .await;
  let result = &compared["result"]["structuredContent"];
  assert!(result["changes"]["total"].as_u64().unwrap() > 0);
  assert!(result["changes"]["items"][0]["delta"].as_f64().unwrap() < 0.0);

  let refused = client
    .call(
      "modify",
      json!({
        "build": spark,
        "out": weaker,
        "changes": [{ "change": "allocate_node", "node": "No Such Passive" }],
      }),
    )
    .await;
  assert!(
    refused["error"]["message"]
      .as_str()
      .unwrap()
      .contains("change 1")
  );

  let replaced = keep("replaced.txt", &encode(SPARK).unwrap());
  client
    .call(
      "modify",
      json!({
        "build": replaced,
        "changes": [{ "change": "set_level", "level": 50 }],
      }),
    )
    .await;
  let level = client.call("inspect", json!({ "build": replaced })).await;
  assert_eq!(level["result"]["structuredContent"]["summary"]["level"], 50);

  let to_a_link = client
    .call(
      "modify",
      json!({
        "build": format!("{}/builds/spark", client.market),
        "changes": [{ "change": "set_level", "level": 50 }],
      }),
    )
    .await;
  assert!(
    to_a_link["error"]["message"]
      .as_str()
      .unwrap()
      .contains("give `out`")
  );
}

async fn reports_on_nodes_in_pages(client: &mut Client, spark: &str) {
  let reported = client
    .call(
      "report",
      json!({ "build": spark, "stat": "CombinedDPS", "reach": 3 }),
    )
    .await;
  let result = &reported["result"]["structuredContent"];
  let nodes = &result["nodes"];
  assert_eq!(nodes["items"].as_array().unwrap().len(), PAGE_SIZE);
  assert!(nodes["total"].as_u64().unwrap() > 2);
  assert!(nodes["items"][0]["change"].as_f64().unwrap() > 0.0);
  assert!(nodes["pages"].as_u64().unwrap() > 1);

  let second = client
    .call(
      "report",
      json!({ "build": spark, "stat": "CombinedDPS", "reach": 3, "page": 2 }),
    )
    .await;
  let page = &second["result"]["structuredContent"]["nodes"];
  assert_eq!(page["page"], 2);
  assert!(!page["items"].as_array().unwrap().is_empty());
  assert_eq!(page["total"], nodes["total"]);
  assert_ne!(page["items"][0], nodes["items"][0]);

  let beyond = client
    .call(
      "report",
      json!({ "build": spark, "stat": "CombinedDPS", "reach": 3, "page": 999 }),
    )
    .await;
  assert!(
    beyond["error"]["message"]
      .as_str()
      .unwrap()
      .contains("no page 999")
  );
}

async fn reads_a_link(client: &mut Client) {
  let link = format!("{}/builds/spark", client.market);
  let answer = client.call("inspect", json!({ "build": link })).await;
  assert_eq!(
    answer["result"]["structuredContent"]["summary"]["class"],
    "Ranger"
  );

  let page = format!("{}/builds/page", client.market);
  let refused = client.call("inspect", json!({ "build": page })).await;
  let message = refused["error"]["message"].as_str().unwrap();
  assert!(message.contains("web page"), "{message}");
  assert!(message.contains("/raw"), "{message}");
}

async fn searches_and_prices(client: &mut Client) {
  let found = client
    .call("lookup", json!({ "kind": "gem", "query": "spark" }))
    .await;
  let result = &found["result"]["structuredContent"];
  assert_eq!(result["gems"]["results"][0]["name"], "Spark");
  assert!(result.get("nodes").is_none());

  let quests = client
    .call("lookup", json!({ "kind": "quest", "query": "clearfell" }))
    .await;
  let result = &quests["result"]["structuredContent"];
  assert_eq!(result["quests"]["results"][0]["area"], "Clearfell");
  assert!(result.get("areas").is_none());

  let priced = client
    .call(
      "prices",
      json!({ "query": "mirror", "categories": ["Currency"] }),
    )
    .await;
  let result = &priced["result"]["structuredContent"];
  assert_eq!(result["prices"]["results"][0]["name"], "Mirror of Kalandra");
  assert_eq!(result["source"], "poe.ninja");
}

async fn looks_up_the_rest(client: &mut Client) {
  let config = client
    .call("lookup", json!({ "kind": "config", "query": "boss" }))
    .await;
  let result = &config["result"]["structuredContent"];
  let names: Vec<_> = result["config"]["results"]
    .as_array()
    .unwrap()
    .iter()
    .map(|option| option["name"].as_str().unwrap())
    .collect();
  assert!(names.contains(&"enemyIsBoss"), "{names:?}");

  let ascendancy = client
    .call("lookup", json!({ "kind": "ascendancy", "query": "witch" }))
    .await;
  let result = &ascendancy["result"]["structuredContent"];
  assert_eq!(result["ascendancies"]["results"][0]["class"], "Witch");

  let minion = client
    .call("lookup", json!({ "kind": "minion", "query": "skeleton" }))
    .await;
  let result = &minion["result"]["structuredContent"];
  assert!(result["minions"]["total"].as_u64().unwrap() > 0, "{result}");

  let rune = client
    .call("lookup", json!({ "kind": "rune", "query": "rune" }))
    .await;
  let result = &rune["result"]["structuredContent"];
  assert!(result["runes"]["total"].as_u64().unwrap() > 0, "{result}");

  let base = client
    .call("lookup", json!({ "kind": "base", "query": "helmet" }))
    .await;
  let result = &base["result"]["structuredContent"];
  assert!(result["bases"]["total"].as_u64().unwrap() > 0, "{result}");

  let affix = client
    .call(
      "lookup",
      json!({ "kind": "affix", "query": "to maximum life" }),
    )
    .await;
  let result = &affix["result"]["structuredContent"];
  assert!(result["affixes"]["total"].as_u64().unwrap() > 0, "{result}");
}

async fn prices_a_whole_build(client: &mut Client, spark: &str) {
  let answer = client.call("cost", json!({ "build": spark })).await;
  let result = &answer["result"]["structuredContent"];
  assert_eq!(result["source"], "poe.ninja", "{answer}");
  assert!(result["lines"].is_array());
  assert!(result["total"]["divine"].is_number());

  let refused = client
    .call("cost", json!({ "build": "file:///nowhere/build.txt" }))
    .await;
  assert!(refused["error"]["message"].is_string());
}

async fn changes_groups_and_runes_over_the_protocol(
  client: &mut Client,
  spark: &str,
) {
  let out = format!("file://{WORKSHOP}/grouped.txt");
  let modified = client
    .call(
      "modify",
      json!({
        "build": spark,
        "out": out,
        "changes": [
          { "change": "set_group", "group": 1, "label": "Main",
            "include_in_full_dps": true },
          { "change": "set_config", "name": "enemyIsBoss", "value": "Boss" },
        ],
      }),
    )
    .await;
  let result = &modified["result"]["structuredContent"];
  assert_eq!(result["made"].as_array().unwrap().len(), 2, "{modified}");

  let inspected = client.call("inspect", json!({ "build": out })).await;
  let group = &inspected["result"]["structuredContent"]["summary"]["skills"][0];
  assert_eq!(group["label"], "Main");
  assert_eq!(group["include_in_full_dps"], true);
}

async fn reads_the_damage_of_a_skill(client: &mut Client, spark: &str) {
  let dps = client
    .call("inspect", json!({ "build": spark, "section": "dps" }))
    .await;
  let result = &dps["result"]["structuredContent"]["dps"];
  assert_eq!(result["skill"], "Spark", "{dps}");
  assert_eq!(result["group"], 1);
  assert!(result["stats"]["TotalDPS"].as_f64().unwrap() > 0.0);
  assert!(result.get("breakdown").is_none());

  // NOTE: the lines of a breakdown come in pages of their own size
  let first = client
    .call(
      "inspect",
      json!({ "build": spark, "section": "dps", "stat": "TotalDPS" }),
    )
    .await;
  let lines = &first["result"]["structuredContent"]["dps"]["breakdown"];
  assert_eq!(
    lines["items"].as_array().unwrap().len(),
    PAGE_SIZE,
    "{first}"
  );
  assert_eq!(lines["page_size"], PAGE_SIZE);
  assert!(lines["pages"].as_u64().unwrap() > 1);
  let second = client
    .call(
      "inspect",
      json!({
        "build": spark, "section": "dps", "stat": "TotalDPS", "page": 2
      }),
    )
    .await;
  let page = &second["result"]["structuredContent"]["dps"]["breakdown"];
  assert_eq!(page["page"], 2);
  assert_ne!(page["items"][0], lines["items"][0]);

  for (arguments, expected) in [
    (
      json!({ "section": "dps", "stat": "NoSuchStat" }),
      "no lines",
    ),
    (
      json!({ "section": "dps", "skill": "Nope" }),
      "no skill group",
    ),
    (
      json!({ "section": "items", "stat": "TotalDPS" }),
      "section `dps`",
    ),
  ] {
    let mut arguments = arguments;
    arguments["build"] = json!(spark);
    let refused = client.call("inspect", arguments).await;
    let message = refused["error"]["message"].as_str().unwrap();
    assert!(message.contains(expected), "{message}");
  }
}

async fn starts_a_build(client: &mut Client) {
  let path = format!("{WORKSHOP}/started.txt");
  std::fs::remove_file(&path).ok();
  let out = format!("file://{path}");
  let started = client
    .call("new", json!({ "out": out, "class": "Witch", "level": 12 }))
    .await;
  let result = &started["result"]["structuredContent"];
  assert_eq!(result["written_to"], out.as_str(), "{started}");
  assert_eq!(result["summary"]["class"], "Witch");
  assert_eq!(result["summary"]["level"], 12);
  assert_eq!(result["summary"]["skills"], json!([]));

  let inspected = client.call("inspect", json!({ "build": out })).await;
  let summary = &inspected["result"]["structuredContent"]["summary"];
  assert_eq!(summary["class"], "Witch");

  let again = client
    .call("new", json!({ "out": out, "class": "Witch" }))
    .await;
  let message = again["error"]["message"].as_str().unwrap();
  assert!(message.contains("there already"), "{message}");

  let unknown = client
    .call(
      "new",
      json!({ "out": format!("file://{WORKSHOP}/unknown.txt"), "class": "Nobody" }),
    )
    .await;
  let message = unknown["error"]["message"].as_str().unwrap();
  assert!(message.contains("there is no class"), "{message}");
  assert!(!std::path::Path::new(&format!("{WORKSHOP}/unknown.txt")).exists());
}

// NOTE: writes a build where the test can read it, and says where as a ref
fn keep(name: &str, text: &str) -> String {
  let path = format!("{WORKSHOP}/{name}");
  std::fs::create_dir_all(WORKSHOP).unwrap();
  std::fs::write(&path, text).unwrap();
  format!("file://{path}")
}

async fn start() -> Client {
  let market = MockServer::start().await;
  Mock::given(method("GET"))
    .and(path("/economy/exchange/current/overview"))
    .respond_with(ResponseTemplate::new(200).set_body_json(json!({
      "core": {
        "items": [],
        "rates": { "chaos": 25.0, "exalted": 200.0 },
        "primary": "divine",
        "secondary": "chaos"
      },
      "lines": [{ "id": "mirror", "primaryValue": 800.0 }],
      "items": [
        { "id": "mirror", "name": "Mirror of Kalandra", "category": "Currency" }
      ]
    })))
    .mount(&market)
    .await;
  Mock::given(method("GET"))
    .and(path("/builds/spark"))
    .respond_with(
      ResponseTemplate::new(200).set_body_string(encode(SPARK).unwrap()),
    )
    .mount(&market)
    .await;
  Mock::given(method("GET"))
    .and(path("/builds/page"))
    .respond_with(
      ResponseTemplate::new(200)
        .set_body_string("<!DOCTYPE html><html></html>"),
    )
    .mount(&market)
    .await;
  let settings = Settings {
    ninja_url: market.uri(),
    page_size: PAGE_SIZE,
    table_page_size: PAGE_SIZE,
    ..Settings::default()
  };
  let market_uri = market.uri();
  let engine = Engine::boot(Source::embedded().unwrap(), &settings).unwrap();
  rustls_graviola::default_provider().install_default().ok();
  // NOTE: the mock speaks plain HTTP, and a client that trusts the
  // certificates of the system cannot be made where there are none, like in
  // the build sandbox
  let client = reqwest::Client::builder()
    .danger_accept_invalid_certs(true)
    .build()
    .unwrap();
  let builds = Builds::new(client.clone(), &settings);
  let ninja = Ninja::new(client, &settings);

  let (client_end, server_end) = tokio::io::duplex(1 << 20);
  tokio::spawn(async move {
    // NOTE: the mock market lives as long as the server does
    let _market = market;
    let service = McpPoe2::new(engine, settings, ninja, builds)
      .unwrap()
      .serve(server_end)
      .await
      .unwrap();
    service.waiting().await.unwrap();
  });
  let (reader, writer) = tokio::io::split(client_end);
  Client {
    lines: BufReader::new(reader).lines(),
    writer,
    next_id: 1,
    market: market_uri,
  }
}

impl Client {
  async fn request(&mut self, method: &str, params: Value) -> Value {
    let id = self.next_id;
    self.next_id = self.next_id.saturating_add(1);
    self.send(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }))
            .await;
    loop {
      let line = self
        .lines
        .next_line()
        .await
        .unwrap()
        .expect("the server hung up");
      let message: Value = serde_json::from_str(&line)
        .unwrap_or_else(|error| panic!("not JSON ({error}): {line}"));
      if message["id"] == json!(id) {
        return message;
      }
    }
  }

  async fn call(&mut self, tool: &str, arguments: Value) -> Value {
    self
      .request(
        "tools/call",
        json!({ "name": tool, "arguments": arguments }),
      )
      .await
  }

  async fn notify(&mut self, method: &str) {
    self
      .send(json!({ "jsonrpc": "2.0", "method": method }))
      .await;
  }

  async fn send(&mut self, message: Value) {
    let mut line = message.to_string();
    line.push('\n');
    self.writer.write_all(line.as_bytes()).await.unwrap();
  }
}
