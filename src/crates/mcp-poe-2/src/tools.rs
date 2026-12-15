//! What each tool does, as plain functions over an [`Engine`], or over
//! [`Ninja`] for the prices.
//!
//! The server only wires these to the protocol, and reads and writes the
//! builds they are about: a function here is given the text of a build's code.
//! The doc comments on the request types are what an AI sees as the tool's
//! instructions, so they are written to it.
//!
//! The requests and the answers are in their own files, and each tool has its
//! file for what it does. Everything public is re-exported here.

mod answers;
mod calculate;
mod edit;
mod inspect;
mod loading;
mod lookup;
mod market;
mod optimize;
mod power;
mod pricing;
mod requests;

pub use answers::{
  Calculation, Comparison, CostAnswer, CostLine, Dps, EngineMessage,
  Inspection, LookupResponse, Modification, NewBuild, OptimizeAnswer,
  PowerAnswer, PriceAnswer, PriceNote, Standing, Total,
};
pub use calculate::{calculate, compare};
pub use edit::{Created, Modified, create, modify};
pub use inspect::inspect;
pub use lookup::lookup;
pub use market::{MarketPrices, market_prices};
pub use optimize::optimize;
pub use power::power;
pub use pricing::{Want, WantKind, cost, price, wants};
pub use requests::{
  CalcRequest, CompareRequest, CostRequest, InspectRequest, LookupKind,
  LookupRequest, ModifyRequest, NewBuildRequest, OptimizeRequest, PriceRequest,
  ReportRequest, Section, Show,
};
