-- Plain values out of what PoB has: whole numbers, empty text, and lists in
-- an order that does not change between runs.

local api, lib = ...

local function integer(value)
  if type(value) == "number" then
    return math.floor(value)
  end
  return nil
end
lib.integer = integer

local function blank(value)
  if value == nil or value == "" then
    return nil
  end
  return value
end
lib.blank = blank

-- The items of entries, which are a key and an item, by name and then by key.
-- The order has to be the same on every run, because the search in Rust keeps
-- it for things that match equally.
local function listed(entries)
  table.sort(entries, function(left, right)
    if left.item.name ~= right.item.name then
      return left.item.name < right.item.name
    end
    return left.key < right.key
  end)
  local items = {}
  for index, entry in ipairs(entries) do
    items[index] = entry.item
  end
  return items
end
lib.listed = listed

-- PoB marks colors in its text with `^7` and `^x` and six hex digits
local function plain(text)
  local stripped = tostring(text):gsub("%^x%x%x%x%x%x%x", ""):gsub("%^%d", "")
  return stripped
end
lib.plain = plain

local function copyList(list)
  local copy = {}
  for index, value in ipairs(list or {}) do
    copy[index] = value
  end
  return copy
end
lib.copyList = copyList
