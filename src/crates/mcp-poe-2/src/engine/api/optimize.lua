-- What the search for a better build tries. Rust picks the moves and this
-- only calculates them.

local api, lib = ...

local choices = lib.choices
local choicesOf = lib.choicesOf
local gemIn = lib.gemIn
local gemNamed = lib.gemNamed
local groupNumbered = lib.groupNumbered
local listed = lib.listed
local slotInUse = lib.slotInUse
local statOf = lib.statOf
local uniqueText = lib.uniqueText

-- What the search tries. Nothing here changes the build for good: a move is
-- calculated and everything is put back, so the search can try the next one.

local function numbers(output, names)
  local values = {}
  for _, name in ipairs(names) do
    local value = statOf(output, name)
    local finite = type(value) == "number"
      and value == value
      and value ~= math.huge
      and value ~= -math.huge
    if finite then
      values[name] = value
    end
  end
  return values
end

local function fullDpsAmong(names)
  for _, name in ipairs(names) do
    if name == "FullDPS" then
      return true
    end
  end
  return false
end

local function sharedCalculator()
  if not lib.calculator then
    lib.calculator, lib.calculated = build.calcsTab:GetMiscCalculator()
  end
  return lib.calculator, lib.calculated
end

-- NOTE: nodes that a search never moves: the ones of an ascendancy and the
-- start of a class, which are not paid for with the same points, sockets that
-- may hold a jewel, nodes with a choice that a move would have to make, and
-- nodes that belong to one weapon set
local function movable(node)
  local choices = choicesOf(node)
  return node.type ~= "ClassStart"
    and node.type ~= "Socket"
    and not node.ascendancyName
    and not node.isProxy
    and #choices == 0
    and (node.allocMode or 0) == 0
end

-- The nodes the search can drop, which are the ones at the end of a branch,
-- because dropping the middle of one takes what hangs on it, and the nodes it
-- can take with the nodes on the way to them. Each comes with the stats that
-- the build would have after the move, so that the search can pick which to
-- try for real.
function api.passive_moves(names, reach)
  local calculate, base = sharedCalculator()
  local full = fullDpsAmong(names)
  local env = build.calcsTab.mainEnv
  local count = 0
  local drops, adds = {}, {}
  for id, node in pairs(build.spec.nodes) do
    if movable(node) and not env.grantedPassives[id] then
      if node.alloc then
        local neighbors = 0
        for _, other in ipairs(node.linked or {}) do
          if other.alloc then
            neighbors = neighbors + 1
          end
        end
        if neighbors <= 1 then
          count = count + 1
          drops[#drops + 1] = {
            key = tostring(id),
            item = {
              id = id,
              name = tostring(node.name),
              values = numbers(
                calculate({ removeNodes = { [node] = true } }, full),
                names
              ),
            },
          }
        end
      elseif node.path and #node.path <= reach and node.modKey ~= "" then
        local along, ids, fine = {}, {}, true
        for index, step in ipairs(node.path) do
          along[step] = true
          ids[index] = step.id
          fine = fine and movable(step)
        end
        if fine then
          count = count + 1
          adds[#adds + 1] = {
            key = tostring(id),
            item = {
              id = id,
              name = tostring(node.name),
              cost = #node.path,
              path = ids,
              values = numbers(calculate({ addNodes = along }, full), names),
            },
          }
        end
      end
    end
  end
  return {
    base = numbers(base, names),
    drops = listed(drops),
    adds = listed(adds),
    calculations = count,
  }
end

-- Every unique item that a slot of the build can hold, which is Path of
-- Building's own idea of what fits. A slot that does nothing is left out: a
-- flask or charm that is off, a slot of the other weapon set.
local items = {}

local function uniqueItem(name, variant)
  local key = name:lower() .. "|" .. tostring(variant or 0)
  if items[key] == nil then
    local item = new("Item"):Item(uniqueText(name))
    if not item.base then
      items[key] = false
    else
      if variant then
        item.variant = variant
        item:BuildAndParseRaw()
      end
      items[key] = item
    end
  end
  return items[key] or nil
end

function api.unique_moves(slots)
  local tab = build.itemsTab
  local entries = {}
  local wanted = {}
  for _, name in ipairs(slots) do
    wanted[name] = true
  end
  local usable = {}
  for _, slot in ipairs(tab.orderedSlots or {}) do
    local listed_slot = #slots == 0 or wanted[slot.slotName]
    local off = slot.controls and slot.controls.activate and not slot.active
    local other = slot.weaponSet
      and slot.weaponSet ~= tab.activeItemSet.weaponSet
    if listed_slot and slotInUse(slot) and not off and not other then
      usable[#usable + 1] = slot
    end
  end
  local seen = {}
  for _, texts in pairs(data.uniques) do
    for _, text in ipairs(type(texts) == "table" and texts or {}) do
      local name = type(text) == "string" and text:match("^[^\r\n]+")
      if name and not seen[name:lower()] then
        seen[name:lower()] = true
        local item = uniqueItem(name)
        if item then
          local variants = item.variantList and #item.variantList or 0
          for _, slot in ipairs(usable) do
            local valid, fits =
              pcall(tab.IsItemValidForSlot, tab, item, slot.slotName)
            if valid and fits then
              entries[#entries + 1] = {
                key = slot.slotName,
                item = {
                  name = name,
                  slot = slot.slotName,
                  variants = variants > 1 and variants or nil,
                },
              }
            end
          end
        end
      end
    end
  end
  table.sort(entries, function(left, right)
    if left.key ~= right.key then
      return left.key < right.key
    end
    return left.item.name < right.item.name
  end)
  local moves = {}
  for index, entry in ipairs(entries) do
    moves[index] = entry.item
  end
  return moves
end

-- What the build would have after a move, as the numbers of `names`. The move
-- is one of the kinds the search makes.
function api.try(move, names)
  local full = fullDpsAmong(names)
  if move.kind == "passives" then
    local drop, take = {}, {}
    for _, id in ipairs(move.remove or {}) do
      drop[build.spec.nodes[id]] = true
    end
    for _, id in ipairs(move.add or {}) do
      for _, step in ipairs(build.spec.nodes[id].path or {}) do
        take[step] = true
      end
    end
    return numbers(
      sharedCalculator()({ removeNodes = drop, addNodes = take }, full),
      names
    )
  elseif move.kind == "unique" then
    local item = uniqueItem(move.unique, move.variant)
    if not item then
      error(string.format("PoB cannot read %s", move.unique), 0)
    end
    local override = { repSlotName = move.slot, repItem = item }
    return numbers(sharedCalculator()(override, full), names)
  elseif move.kind == "gem" then
    local group = groupNumbered(move.group)
    local _, instance = gemIn(group, move.gem)
    if not instance then
      error(string.format("group %d has no %s", move.group, move.gem), 0)
    end
    local id, gem = gemNamed(move.with)
    local saved = {
      gemId = instance.gemId,
      nameSpec = instance.nameSpec,
      level = instance.level,
    }
    instance.gemId, instance.nameSpec, instance.level =
      id, gem.name, gem.naturalMaxLevel
    build.skillsTab:ProcessSocketGroup(group)
    local tried, result = pcall(function()
      local calculate = build.calcsTab:GetMiscCalculator()
      return numbers(calculate({}, full), names)
    end)
    instance.gemId, instance.nameSpec, instance.level =
      saved.gemId, saved.nameSpec, saved.level
    build.skillsTab:ProcessSocketGroup(group)
    if not tried then
      error(result, 0)
    end
    return result
  end
  error(string.format("%s is not a kind of move", tostring(move.kind)), 0)
end
