//! Answers that are too long for one reply, in pages.
//!
//! A tool that can find a lot takes a `page`, and answers with that page of
//! its list, how many pages there are, how many items a page holds and how
//! long the whole list is. The
//! same request always gives the same page, and [`Pages`] keeps what a tool
//! calculated for a while, so asking for page two does not calculate it again.

use std::any::Any;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Result, anyhow, bail};
use moka::sync::Cache;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::settings::Settings;

/// One page of a list that may be longer
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Page<T> {
  /// This page of the list
  pub items: Vec<T>,
  /// How long the whole list is
  pub total: usize,
  /// How many items a full page holds
  pub page_size: usize,
  /// Which page this is, counting from 1
  pub page: usize,
  /// How many pages there are. Ask again with `page` to read the others.
  pub pages: usize,
}

/// What tools calculated and the pages they cut from it
#[derive(Debug, Clone)]
pub struct Pages {
  size: usize,
  lines: usize,
  cache: Cache<String, Arc<dyn Any + Send + Sync>>,
}

impl Pages {
  /// Pages of `size` items, and of the same number of lines of text. What a
  /// tool calculated is kept for `keep`, and at most `capacity` answers are
  /// kept.
  pub fn new(size: usize, keep: Duration, capacity: u64) -> Self {
    Self {
      size: size.max(1),
      lines: size.max(1),
      cache: Cache::builder()
        .max_capacity(capacity)
        .time_to_live(keep)
        .build(),
    }
  }

  /// Pages as the settings say
  pub fn from_settings(settings: &Settings) -> Self {
    Self::new(
      settings.page_size,
      Duration::from_secs(settings.page_cache_seconds),
      settings.max_pages_kept,
    )
    .with_lines(settings.table_page_size)
  }

  /// The same pages, with `lines` lines of text in a page of lines, which
  /// are shorter than the items of a list
  #[must_use]
  pub fn with_lines(mut self, lines: usize) -> Self {
    self.lines = lines.max(1);
    self
  }

  /// What `make` calculates, kept under `key` so that the next call with the
  /// same key does not calculate it again. Calls that come together with one
  /// key wait for the first to finish.
  ///
  /// ```
  /// use std::time::Duration;
  /// use mcp_poe_2::pages::{Pages, key};
  ///
  /// let pages = Pages::new(2, Duration::from_secs(60), 8);
  /// let key = key("numbers", &["1 to 3"]);
  /// let list = pages.cached(&key, || Ok(vec![1, 2, 3]))?;
  /// let again = pages.cached(&key, || unreachable!("it was kept"))?;
  /// assert_eq!(pages.page(&list, Some(2))?.items, [3]);
  /// assert_eq!(again, list);
  /// # Ok::<(), anyhow::Error>(())
  /// ```
  pub fn cached<R>(
    &self,
    key: &str,
    make: impl FnOnce() -> Result<R>,
  ) -> Result<Arc<R>>
  where
    R: Send + Sync + 'static,
  {
    let kept = self
      .cache
      .try_get_with(key.to_string(), || {
        make().map(|made| {
          let kept: Arc<dyn Any + Send + Sync> = Arc::new(made);
          kept
        })
      })
      .map_err(|error| anyhow!("{error:#}"))?;
    kept
      .downcast::<R>()
      .map_err(|_| anyhow!("the answer kept for {key} is of another kind"))
  }

  /// Page `page` of `items`, the first when it is not given
  pub fn page<T: Clone>(
    &self,
    items: &[T],
    page: Option<usize>,
  ) -> Result<Page<T>> {
    cut(items, page, self.size)
  }

  /// Page `page` of the lines of a text, the first when it is not given. A
  /// page of lines holds as many as `table_page_size` says.
  pub fn page_lines(
    &self,
    lines: &[String],
    page: Option<usize>,
  ) -> Result<Page<String>> {
    cut(lines, page, self.lines)
  }

  /// The first page of `items`, for a tool that has no `page` of its own
  pub fn top<T: Clone>(&self, items: &[T]) -> Page<T> {
    Page {
      items: items.iter().take(self.size).cloned().collect(),
      total: items.len(),
      page_size: self.size,
      page: 1,
      pages: items.len().div_ceil(self.size).max(1),
    }
  }
}

fn cut<T: Clone>(
  items: &[T],
  page: Option<usize>,
  size: usize,
) -> Result<Page<T>> {
  let total = items.len();
  let pages = total.div_ceil(size).max(1);
  let page = page.unwrap_or(1);
  if page == 0 || page > pages {
    bail!(
      "there is no page {page}: the list has {total} items, which is \
       {pages} {} of {size}, counting from 1",
      if pages == 1 { "page" } else { "pages" },
    );
  }
  Ok(Page {
    items: items
      .iter()
      .skip(size.saturating_mul(page.saturating_sub(1)))
      .take(size)
      .cloned()
      .collect(),
    total,
    page_size: size,
    page,
    pages,
  })
}

/// What to keep a tool's answer under: the tool, and everything the answer
/// depends on, such as the text of the build and the options. Leave `page` out.
pub fn key(tool: &str, parts: &[&str]) -> String {
  let mut hasher = DefaultHasher::new();
  parts.hash(&mut hasher);
  format!("{tool}:{:016x}", hasher.finish())
}

#[cfg(test)]
mod tests {
  use std::sync::atomic::{AtomicUsize, Ordering};

  use super::*;

  fn pages(size: usize) -> Pages {
    Pages::new(size, Duration::from_secs(60), 8)
  }

  #[test]
  fn a_short_list_is_one_page() {
    let page = pages(5).page(&["a", "b"], None).unwrap();
    assert_eq!(page.items, ["a", "b"]);
    assert_eq!((page.total, page.page, page.pages), (2, 1, 1));
    assert_eq!(page.page_size, 5);
  }

  #[test]
  fn an_empty_list_is_one_empty_page() {
    let page = pages(5).page::<u8>(&[], None).unwrap();
    assert_eq!((page.items.len(), page.total, page.pages), (0, 0, 1));
  }

  #[test]
  fn a_long_list_comes_in_pages_to_the_end() {
    let pages = pages(2);
    let list: Vec<u32> = (1..=5).collect();
    let first = pages.page(&list, None).unwrap();
    assert_eq!(first.items, [1, 2]);
    assert_eq!((first.total, first.pages), (5, 3));
    assert_eq!(pages.page(&list, Some(2)).unwrap().items, [3, 4]);
    assert_eq!(pages.page(&list, Some(3)).unwrap().items, [5]);
  }

  #[test]
  fn a_page_that_is_not_there_says_how_many_are() {
    let list = [1, 2, 3];
    let pages = pages(2);
    let error = pages.page(&list, Some(3)).unwrap_err().to_string();
    assert!(error.contains("no page 3"), "{error}");
    assert!(error.contains("2 pages"), "{error}");
    assert!(pages.page(&list, Some(0)).is_err());
  }

  #[test]
  fn lines_have_a_page_size_of_their_own() {
    let pages = pages(5).with_lines(2);
    let lines: Vec<String> = ["a", "b", "c"].map(String::from).to_vec();
    let page = pages.page_lines(&lines, Some(2)).unwrap();
    assert_eq!(page.items, ["c"]);
    assert_eq!((page.page_size, page.pages), (2, 2));
    assert_eq!(pages.page(&lines, None).unwrap().page_size, 5);
  }

  #[test]
  fn the_top_is_the_first_page_with_the_total() {
    let top = pages(2).top(&[1, 2, 3, 4, 5]);
    assert_eq!(top.items, [1, 2]);
    assert_eq!((top.total, top.page, top.pages), (5, 1, 3));
    assert_eq!(top.page_size, 2);
  }

  #[test]
  fn what_was_calculated_is_not_calculated_again() {
    let pages = pages(2);
    let calculations = AtomicUsize::new(0);
    let make = || {
      calculations.fetch_add(1, Ordering::SeqCst);
      Ok(vec![1, 2, 3])
    };
    let key = key("test", &["a build", "an option"]);
    let first = pages.cached(&key, make).unwrap();
    let second = pages.cached(&key, make).unwrap();
    assert_eq!(first, second);
    assert_eq!(calculations.load(Ordering::SeqCst), 1);

    let other = super::key("test", &["a build", "another option"]);
    pages.cached(&other, make).unwrap();
    assert_eq!(calculations.load(Ordering::SeqCst), 2);
  }

  #[test]
  fn a_failure_is_not_kept() {
    let pages = pages(2);
    let key = key("test", &["x"]);
    let error = pages.cached::<u8>(&key, || bail!("it broke")).unwrap_err();
    assert!(error.to_string().contains("it broke"));
    assert_eq!(*pages.cached(&key, || Ok(7_u8)).unwrap(), 7);
  }

  #[test]
  fn what_was_calculated_is_forgotten_after_a_while() {
    let pages = Pages::new(2, Duration::from_millis(20), 8);
    let key = key("test", &["x"]);
    assert_eq!(*pages.cached(&key, || Ok(1_u8)).unwrap(), 1);
    std::thread::sleep(Duration::from_millis(60));
    assert_eq!(*pages.cached(&key, || Ok(2_u8)).unwrap(), 2);
  }

  #[test]
  fn keys_differ_by_tool_and_by_every_part() {
    assert_ne!(key("a", &["x"]), key("b", &["x"]));
    assert_ne!(key("a", &["x", "y"]), key("a", &["xy"]));
  }
}
