-- What the build holds: the saved XML, the items in their slots, the passive
-- nodes taken and the configuration.

local api, lib = ...

local blank = lib.blank
local choices = lib.choices
local choicesOf = lib.choicesOf
local integer = lib.integer
local listed = lib.listed

-- What PoB saves a build as, which is the XML that a code holds. PoB's own
-- way of saving writes a file, and nothing here may write one, so the parts
-- it puts together are put together here.
function api.save()
  local root = { elem = "PathOfBuilding2" }
  local header = { elem = "Build" }
  build:Save(header)
  root[#root + 1] = header
  local names = {}
  for name in pairs(build.savers) do
    names[#names + 1] = name
  end
  table.sort(names)
  for _, name in ipairs(names) do
    local section = { elem = name }
    build.savers[name]:Save(section)
    root[#root + 1] = section
  end
  local xml, problem = common.xml.ComposeXML(root)
  if not xml then
    error("PoB could not save the build: " .. tostring(problem), 0)
  end
  return xml
end

-- Whether the build can put runes on the character itself, which a node of the
-- Martial Artist gives. It is known once PoB has calculated.
local function characterRunesOn()
  local env = build.calcsTab.mainEnv
  if not (env and env.modDB) then
    return false
  end
  return env.modDB:Flag(nil, "SocketRunesOnCharacter") == true
end
lib.characterRunesOn = characterRunesOn

-- Whether a slot can hold an item at all right now, which is PoB's own
-- idea: the socket of a passive node has to be taken, and a socket in an item
-- needs the item to have one
local function slotInUse(slot)
  if slot.nodeId and not build.spec.allocNodes[slot.nodeId] then
    return false
  end
  return not slot.inactive
end
lib.slotInUse = slotInUse

-- Every slot that can hold an item, empty ones too, with the text of the item
-- in it. The slots for runes on the character come last, when the build has
-- them.
function api.items()
  local slots = {}
  for _, slot in ipairs(build.itemsTab.orderedSlots or {}) do
    if slotInUse(slot) then
      local item = build.itemsTab.items[slot.selItemId]
      local runes = {}
      for index, rune in ipairs(item and item.runes or {}) do
        runes[index] = rune
      end
      local active = nil
      if slot.controls and slot.controls.activate then
        active = slot.active == true
      end
      slots[#slots + 1] = {
        slot = slot.slotName,
        name = item and (item.title or item.name) or nil,
        base = item and blank(item.baseName) or nil,
        rarity = item and blank(item.rarity) or nil,
        sockets = item and integer(item.itemSocketCount) or nil,
        runes = runes,
        text = item and blank(item.raw) or nil,
        -- NOTE: only flasks and charms have a switch, and one that is off
        -- does nothing
        active = active,
      }
    end
  end
  if characterRunesOn() then
    for _, name in ipairs(build.itemsTab.runeSlotOrder or {}) do
      local chosen = build.itemsTab.runeSlots[name]:GetSelValue()
      slots[#slots + 1] = {
        slot = name,
        sockets = 1,
        runes = { chosen and chosen.name or "None" },
      }
    end
  end
  return slots
end

function api.passives()
  local entries = {}
  for id, node in pairs(build.spec.allocNodes) do
    if node.type ~= "ClassStart" and type(node.name) == "string" then
      entries[#entries + 1] = {
        key = id,
        item = {
          id = id,
          name = node.name,
          kind = blank(node.type),
          ascendancy = blank(node.ascendancyName),
          weapon_set = (node.allocMode or 0) > 0 and integer(node.allocMode)
            or nil,
          choices = choicesOf(build.spec.tree.nodes[id] or node),
          stats = node.sd or {},
        },
      }
    end
  end
  return listed(entries)
end

-- The options of the configuration that have a value, which is what differs
-- from the defaults
function api.config()
  local entries = {}
  for name, value in pairs(build.configTab.input) do
    local kind = type(value)
    if kind == "boolean" or kind == "number" or kind == "string" then
      entries[#entries + 1] =
        { key = name, item = { name = name, value = value } }
    end
  end
  return listed(entries)
end
