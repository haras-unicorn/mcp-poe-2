//! Reading builds from a link, which is played by a mock server.

// NOTE: cargo always builds this file as a test, and the attribute tells clippy
// that everything in it, helpers included, may unwrap and index like a test
#![cfg(test)]

use mcp_poe_2::refs::{BuildRef, Builds};
use mcp_poe_2::settings::Settings;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn a_link_is_asked_once_and_remembered() {
  let server = MockServer::start().await;
  // NOTE: the mock expects to be asked once, so a second answer from the
  // server fails the test when it drops
  Mock::given(method("GET"))
    .and(path("/raw"))
    .respond_with(ResponseTemplate::new(200).set_body_string("eNrtV"))
    .expect(1)
    .mount(&server)
    .await;
  let builds = builds();
  let link = BuildRef::parse(&format!("{}/raw", server.uri())).unwrap();

  assert_eq!(builds.read(&link).await.unwrap(), "eNrtV");
  assert_eq!(builds.read(&link).await.unwrap(), "eNrtV");
}

fn builds() -> Builds {
  rustls_graviola::default_provider().install_default().ok();
  // NOTE: the mock speaks plain HTTP, and a client that trusts the
  // certificates of the system cannot be made where there are none, like in
  // the build sandbox
  let client = reqwest::Client::builder()
    .danger_accept_invalid_certs(true)
    .build()
    .unwrap();
  Builds::new(client, &Settings::default())
}
