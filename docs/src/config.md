# Configuration

Every setting can be given in a file, `mcp-poe-2.toml` in the current directory
or the one named by `--config`, and in the environment as `MCP_POE_2__<KEY>`,
for example `MCP_POE_2__LEAGUE`. The environment wins. A missing
`mcp-poe-2.toml` is fine, and a missing file named by `--config` is an error.
Lists in the environment are separated by commas.

`mcp-poe-2 config` prints what the server would run with, and
[config.schema.json](config.schema.json) is the JSON Schema of all of it, with
every default.

## The server

- `pob_src`: a checkout of the source of Path of Building to use instead of the
  one in the binary. No default.
- `log_level`: what to log, as a level like `info` or a filter like
  `warn,mcp_poe_2=debug`. Logs are JSON on standard error. Default `info`.

## What answers look like

- `headline_stats`: the stats that `calc` returns when it is not asked for
  specific ones.
- `dps_stats`: the stats that the `dps` section of `inspect` shows for a skill.
- `max_results` (25): how much a lookup returns.
- `page_size` (30), `table_page_size` (40): how many items a page of a long
  answer holds, and how many lines a page of text holds, such as the lines that
  show how a stat was worked out.
- `page_cache_seconds` (900), `max_pages_kept` (64): how long and how many
  calculated answers are kept, so that asking for another page does not
  calculate it again.
- `search_slack` (2): how many letters beyond its own length the letters of a
  word of a search may be spread over in a name. A bigger number forgives more
  missing letters, and lets more nonsense match.
- `stat_tolerance` (1e-9): a stat that moves by less than this did not change.

## Builds

- `max_code_bytes` (1 MiB), `max_inflated_bytes` (64 MiB): how large a PoB code
  may be, as text and once unpacked. The same limits hold for a build read from
  a link.
- `link_cache_seconds` (3600), `max_links_kept` (64): how long and how many of
  the builds read from a link are kept. A file is read every time, because
  `modify` writes it.
- `max_console_lines` (200): how many distinct messages are kept of what PoB
  prints while it works.

## Reports and the search for better builds

- `power_reach` (4), `max_power_reach` (8): how many passive points away
  `report` scores nodes, and the furthest it may be asked to. Every node scored
  is a calculation.
- `optimize_evaluations` (5000), `optimize_seconds` (30): the most calculations
  and the longest time a search of `optimize` may take. A caller can lower them,
  not raise them.
- `optimize_min_gain` (0.0005): how much better a move has to make the stat, as
  a share, to count.
- `optimize_verify` (40): how many of the moves that rank best are calculated
  for real in each round.
- `optimize_reach` (2): how many passive points away a node may be.

## Prices

- `league` (`Conquerors of Wraeclast`): the league that prices are for when the
  caller names none, by the name poe.ninja shows. It changes every league, so it
  is the setting to update when a league ends.
- `price_categories`, `item_categories`: which poe.ninja categories `prices`
  searches when the caller names none. The first are things traded in bulk, the
  second are unique items priced one by one.
- `ninja_url`: where poe.ninja's API starts.
- `ninja_contact`: how poe.ninja can reach whoever runs the server, for example
  an email address or a link. poe.ninja asks the programs that use its API to
  say who they are, so it is added to the `User-Agent` of the requests to
  poe.ninja, as `mcp-poe-2/<version> (<contact>)`, and of no other request. It
  has no default. A mail alias is enough.
- `price_cache_seconds` (3600): how long a price list is kept before poe.ninja
  is asked again. poe.ninja refreshes its Path of Exile 2 prices about once an
  hour and blocks clients that ask too much.
- `request_timeout_seconds` (20), `max_price_bytes` (8 MiB): how long to wait
  for poe.ninja, and the most it may answer with.
- `thin_volume` (1.0), `thin_listings` (3): how little traded, in divine orbs,
  or listed makes a price suspect, which an answer says.
