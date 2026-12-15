//! The prices tool against a poe.ninja that is played by a mock server.

// NOTE: cargo always builds this file as a test, and the attribute tells clippy
// that everything in it, helpers included, may unwrap and index like a test
#![cfg(test)]

use mcp_poe_2::ninja::Ninja;
use mcp_poe_2::settings::Settings;
use mcp_poe_2::tools::{
  CostRequest, PriceRequest, Want, WantKind, cost, market_prices, price,
};
use serde_json::{Value, json};
use wiremock::matchers::{header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

const OVERVIEW: &str = "/economy/exchange/current/overview";
const ITEMS: &str = "/economy/stash/current/item/overview";
const LEAGUE: &str = "Conquerors of Wraeclast";

#[tokio::test]
async fn items_are_found_and_the_answer_says_where_from_and_when() {
  let server = MockServer::start().await;
  serve(&server, "Currency", currency(), 1).await;
  serve(&server, "Essences", essences(), 1).await;
  let settings = settings(&server);
  let ninja = ninja(&settings);

  let answer = price(&ninja, &settings, &request("mirror")).await.unwrap();
  assert_eq!(answer.league, LEAGUE);
  assert_eq!(answer.source, "poe.ninja");
  assert!(answer.fetched_at.contains('T'));
  assert_eq!(answer.categories, ["Currency", "Essences"]);
  assert_eq!(answer.prices.results[0].name, "Mirror of Kalandra");
  assert_eq!(answer.prices.results[0].chaos, Some(20_000.0));
  assert!(answer.warnings.is_empty());

  // NOTE: the mocks expect to be asked once, so a second answer from poe.ninja
  // fails the test when the server drops
  let again = price(&ninja, &settings, &request("essence")).await.unwrap();
  assert_eq!(again.prices.results[0].name, "Essence of Battle");
}

#[tokio::test]
async fn poe_ninja_is_told_who_runs_the_server_when_it_is_set() {
  let server = MockServer::start().await;
  Mock::given(method("GET"))
    .and(path(OVERVIEW))
    .and(header(
      "user-agent",
      format!("{} (someone@example.test)", mcp_poe_2::USER_AGENT).as_str(),
    ))
    .respond_with(ResponseTemplate::new(200).set_body_json(currency()))
    .expect(1)
    .mount(&server)
    .await;
  let settings = Settings {
    price_categories: vec!["Currency".to_string()],
    ninja_contact: Some("someone@example.test".to_string()),
    ..settings(&server)
  };

  let answer = price(&ninja(&settings), &settings, &request("mirror"))
    .await
    .unwrap();
  assert_eq!(answer.prices.results[0].name, "Mirror of Kalandra");
}

#[tokio::test]
async fn a_thin_price_is_called_out() {
  let server = MockServer::start().await;
  serve(&server, "Currency", currency(), 1).await;
  serve(&server, "Essences", essences(), 1).await;
  let settings = settings(&server);

  let answer = price(&ninja(&settings), &settings, &request("battle"))
    .await
    .unwrap();
  assert_eq!(answer.warnings.len(), 1);
  assert!(answer.warnings[0].contains("Essence of Battle"));
}

#[tokio::test]
async fn a_name_nobody_has_is_an_answer_with_a_warning() {
  let server = MockServer::start().await;
  serve(&server, "Currency", currency(), 1).await;
  serve(&server, "Essences", essences(), 1).await;
  let settings = settings(&server);

  let answer = price(&ninja(&settings), &settings, &request("zzzz"))
    .await
    .unwrap();
  assert_eq!(answer.prices.total, 0);
  assert!(answer.warnings[0].contains("Nothing in the categories"));
}

#[tokio::test]
async fn unique_gear_is_priced_from_the_item_list() {
  let server = MockServer::start().await;
  Mock::given(method("GET"))
    .and(path(ITEMS))
    .and(query_param("league", LEAGUE))
    .and(query_param("type", "UniqueWeapons"))
    .respond_with(ResponseTemplate::new(200).set_body_json(json!({
      "core": {
        "items": [],
        "rates": { "exalted": 200.0, "chaos": 25.0 },
        "primary": "divine",
        "secondary": "chaos"
      },
      "lines": [
        { "id": 1, "name": "Sable Edge", "baseType": "Covetous Blade",
          "primaryValue": 2.0, "listingCount": 40, "corrupted": false },
        { "id": 2, "name": "Sable Edge", "baseType": "Covetous Blade",
          "primaryValue": 1.0, "listingCount": 1, "corrupted": true }
      ]
    })))
    .expect(1)
    .mount(&server)
    .await;
  let settings = Settings {
    item_categories: vec!["UniqueWeapons".to_string()],
    ..settings(&server)
  };
  let mut asked = request("sable edge covetous blade");
  asked.categories = vec!["UniqueWeapons".to_string()];

  let answer = price(&ninja(&settings), &settings, &asked).await.unwrap();
  assert_eq!(answer.prices.total, 2);
  let best = &answer.prices.results[0];
  assert_eq!(best.base.as_deref(), Some("Covetous Blade"));
  assert_eq!(best.chaos, Some(50.0));
  assert_eq!(best.listings, Some(40));
  assert_eq!(answer.warnings.len(), 1);
  assert!(answer.warnings[0].contains("Sable Edge"));
}

#[tokio::test]
async fn a_search_is_limited_by_the_market_price_of_each_unique() {
  let server = MockServer::start().await;
  Mock::given(method("GET"))
    .and(path(ITEMS))
    .and(query_param("league", LEAGUE))
    .and(query_param("type", "UniqueWeapons"))
    .respond_with(ResponseTemplate::new(200).set_body_json(json!({
      "core": {
        "items": [],
        "rates": { "exalted": 200.0, "chaos": 25.0 },
        "primary": "divine",
        "secondary": "chaos"
      },
      "lines": [
        { "id": 1, "name": "Sable Edge", "baseType": "Covetous Blade",
          "primaryValue": 2.0, "listingCount": 40, "corrupted": false },
        { "id": 2, "name": "Sable Edge", "baseType": "Covetous Blade",
          "primaryValue": 1.0, "listingCount": 1, "corrupted": true }
      ]
    })))
    .mount(&server)
    .await;
  let settings = Settings {
    item_categories: vec!["UniqueWeapons".to_string()],
    ..settings(&server)
  };

  let market = market_prices(&ninja(&settings), &settings, None)
    .await
    .unwrap();
  assert_eq!(market.league, LEAGUE);
  assert!(market.fetched_at.is_some());
  // NOTE: the one that is listed most is the market's price, and not the
  // cheapest
  assert_eq!(market.prices.get("sable edge"), Some(&2.0));
  assert_eq!(market.prices.len(), 1);
}

#[tokio::test]
async fn a_whole_build_is_priced_from_the_lists_asked_for_once() {
  let server = MockServer::start().await;
  serve(&server, "Currency", currency(), 1).await;
  serve(&server, "Essences", essences(), 1).await;
  Mock::given(method("GET"))
    .and(path(ITEMS))
    .and(query_param("type", "UniqueWeapons"))
    .respond_with(ResponseTemplate::new(200).set_body_json(json!({
      "core": {
        "items": [],
        "rates": { "exalted": 200.0, "chaos": 25.0 },
        "primary": "divine",
        "secondary": "chaos"
      },
      "lines": [
        { "id": 1, "name": "Sable Edge", "baseType": "Covetous Blade",
          "primaryValue": 2.0, "listingCount": 40, "corrupted": false },
        { "id": 2, "name": "Sable Edge", "baseType": "Covetous Blade",
          "primaryValue": 1.0, "listingCount": 1, "corrupted": true }
      ]
    })))
    .expect(1)
    .mount(&server)
    .await;
  let settings = Settings {
    item_categories: vec!["UniqueWeapons".to_string()],
    ..settings(&server)
  };
  let wants = vec![
    want(
      "Weapon 1",
      "Sable Edge",
      Some("Covetous Blade"),
      WantKind::Unique,
    ),
    want(
      "Weapon 1 socket 1",
      "Mirror of Kalandra",
      None,
      WantKind::Bulk,
    ),
    want("Helmet", "Doom Crown", None, WantKind::Unique),
    want(
      "Body Armour",
      "Plate",
      None,
      WantKind::Unpriced("a rare has no price".to_string()),
    ),
    want("skill group 1", "Essence of Battle", None, WantKind::Gem),
    want("skill group 1", "Spark", None, WantKind::Gem),
  ];
  let asked = CostRequest {
    build: "file:///nowhere".to_string(),
    league: None,
  };
  let ninja = ninja(&settings);

  let answer = cost(&ninja, &settings, &asked, wants.clone())
    .await
    .unwrap();
  assert_eq!(answer.league, LEAGUE);
  assert_eq!(answer.source, "poe.ninja");
  assert!(answer.fetched_at.is_some());
  // NOTE: a gem nobody lists is left out, and the rest keep their order
  let names: Vec<_> = answer.lines.iter().map(|line| &line.name).collect();
  assert_eq!(
    names,
    [
      "Sable Edge",
      "Mirror of Kalandra",
      "Doom Crown",
      "Plate",
      "Essence of Battle"
    ]
  );
  assert_eq!(answer.lines[0].price.as_ref().unwrap().listings, Some(40));
  assert!(
    answer.lines[2]
      .note
      .as_deref()
      .unwrap()
      .contains("no price")
  );
  assert_eq!(answer.unpriced, 2);
  assert!(
    (answer.total.divine - 802.005).abs() < 1e-9,
    "{:?}",
    answer.total
  );
  assert!(answer.warnings.iter().any(|each| each.contains("Essence")));

  // NOTE: the mocks expect to be asked once, so asking poe.ninja again for
  // the same lists fails the test when the server drops
  cost(&ninja, &settings, &asked, wants).await.unwrap();
}

#[tokio::test]
async fn a_build_with_nothing_to_buy_asks_poe_ninja_nothing() {
  let server = MockServer::start().await;
  let settings = settings(&server);
  let asked = CostRequest {
    build: "file:///nowhere".to_string(),
    league: None,
  };
  let wants = vec![want(
    "Helmet",
    "Plate",
    None,
    WantKind::Unpriced("a rare has no price".to_string()),
  )];
  let answer = cost(&ninja(&settings), &settings, &asked, wants)
    .await
    .unwrap();
  assert_eq!(answer.unpriced, 1);
  assert_eq!(answer.fetched_at, None);
  assert!(server.received_requests().await.unwrap().is_empty());
}

fn want(used_in: &str, name: &str, base: Option<&str>, kind: WantKind) -> Want {
  Want {
    used_in: used_in.to_string(),
    name: name.to_string(),
    base: base.map(String::from),
    kind,
  }
}

#[tokio::test]
async fn a_category_that_fails_is_a_warning_and_not_the_end() {
  let server = MockServer::start().await;
  serve(&server, "Currency", currency(), 1).await;
  Mock::given(method("GET"))
    .and(path(OVERVIEW))
    .and(query_param("type", "Essences"))
    .respond_with(ResponseTemplate::new(500))
    .mount(&server)
    .await;
  let settings = settings(&server);

  let answer = price(&ninja(&settings), &settings, &request("mirror"))
    .await
    .unwrap();
  assert_eq!(answer.prices.results[0].name, "Mirror of Kalandra");
  assert!(answer.warnings[0].contains("Essences could not be searched"));
}

#[tokio::test]
async fn when_nothing_can_be_asked_it_says_why() {
  let server = MockServer::start().await;
  Mock::given(method("GET"))
    .respond_with(ResponseTemplate::new(503))
    .mount(&server)
    .await;
  let settings = settings(&server);

  let error = price(&ninja(&settings), &settings, &request("mirror"))
    .await
    .unwrap_err();
  assert!(format!("{error:#}").contains("could not be asked"));
}

#[tokio::test]
async fn a_league_without_prices_lists_the_leagues_that_have_them() {
  let server = MockServer::start().await;
  Mock::given(method("GET"))
    .and(path(OVERVIEW))
    .respond_with(ResponseTemplate::new(200).set_body_json(json!({
      "core": { "items": [], "rates": {}, "primary": "chaos" },
      "lines": [],
      "items": []
    })))
    .mount(&server)
    .await;
  Mock::given(method("GET"))
    .and(path("/data/index-state"))
    .respond_with(ResponseTemplate::new(200).set_body_json(json!({
      "economyLeagues": [
        { "name": "wraeclast", "displayName": LEAGUE, "hardcore": false },
        { "name": "standard", "displayName": "Standard", "hardcore": false }
      ]
    })))
    .mount(&server)
    .await;
  let settings = settings(&server);
  let mut asked = request("mirror");
  asked.league = Some("Old League".to_string());

  let error = price(&ninja(&settings), &settings, &asked)
    .await
    .unwrap_err();
  let message = format!("{error:#}");
  assert!(message.contains("Old League"));
  assert!(message.contains(LEAGUE) && message.contains("Standard"));
}

#[tokio::test]
async fn an_empty_query_is_refused() {
  let server = MockServer::start().await;
  let settings = settings(&server);
  let error = price(&ninja(&settings), &settings, &request("  "))
    .await
    .unwrap_err();
  assert!(error.to_string().contains("empty"));
}

fn request(query: &str) -> PriceRequest {
  PriceRequest {
    query: query.to_string(),
    categories: Vec::new(),
    league: None,
    limit: None,
  }
}

fn settings(server: &MockServer) -> Settings {
  Settings {
    ninja_url: server.uri(),
    price_categories: vec!["Currency".to_string(), "Essences".to_string()],
    item_categories: Vec::new(),
    ..Settings::default()
  }
}

fn ninja(settings: &Settings) -> Ninja {
  rustls_graviola::default_provider().install_default().ok();
  // NOTE: the mock speaks plain HTTP, and a client that trusts the
  // certificates of the system cannot be made where there are none, like in
  // the build sandbox
  let client = reqwest::Client::builder()
    .danger_accept_invalid_certs(true)
    .build()
    .unwrap();
  Ninja::new(client, settings)
}

async fn serve(server: &MockServer, category: &str, body: Value, times: u64) {
  Mock::given(method("GET"))
    .and(path(OVERVIEW))
    .and(query_param("league", LEAGUE))
    .and(query_param("type", category))
    .respond_with(ResponseTemplate::new(200).set_body_json(body))
    .expect(times)
    .mount(server)
    .await;
}

fn currency() -> Value {
  json!({
    "core": {
      "items": [
        { "id": "divine", "name": "Divine Orb", "category": "Currency" },
        { "id": "chaos", "name": "Chaos Orb", "category": "Currency" }
      ],
      "rates": { "exalted": 200.0, "chaos": 25.0 },
      "primary": "divine",
      "secondary": "chaos"
    },
    "lines": [{
      "id": "mirror",
      "primaryValue": 800.0,
      "volumePrimaryValue": 7000.0,
      "sparkline": { "totalChange": 5.5, "data": [null, 1.0] }
    }],
    "items": [
      { "id": "mirror", "name": "Mirror of Kalandra", "category": "Currency" }
    ]
  })
}

fn essences() -> Value {
  json!({
    "core": {
      "items": [],
      "rates": { "exalted": 200.0, "chaos": 25.0 },
      "primary": "divine",
      "secondary": "chaos"
    },
    "lines": [{
      "id": "essence-of-battle",
      "primaryValue": 0.005,
      "volumePrimaryValue": 0.006
    }],
    "items": [
      {
        "id": "essence-of-battle",
        "name": "Essence of Battle",
        "category": "Essences"
      }
    ]
  })
}
