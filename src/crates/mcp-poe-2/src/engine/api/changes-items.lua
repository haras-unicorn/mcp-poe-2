-- The changes of items, flasks, charms, runes, the weapon set and the
-- configuration.

local api, lib = ...

local changes = lib.changes
local characterRunesOn = lib.characterRunesOn
local configOptionNamed = lib.configOptionNamed
local recalculate = lib.recalculate
local slotInUse = lib.slotInUse
local slotNamed = lib.slotNamed
local uniqueText = lib.uniqueText

function changes.set_item(change)
  local slot = slotNamed(change.slot)
  local text = change.text
  if not text and change.unique then
    text = uniqueText(change.unique)
  end
  if not text then
    error("give the item as `text` or as the name of a `unique`", 0)
  end
  local item = new("Item"):Item(text)
  if not item.base then
    error("PoB could not read that item", 0)
  end
  if change.variant ~= nil then
    local list = item.variantList
    if not list then
      error(string.format("%s has no variants", item.title or item.name), 0)
    end
    local wanted = tostring(change.variant):lower()
    local chosen = tonumber(wanted)
    chosen = chosen and list[chosen] and chosen or nil
    for index, each in ipairs(list) do
      if not chosen and each:lower() == wanted then
        chosen = index
      end
    end
    if not chosen then
      local names = {}
      for index, each in ipairs(list) do
        names[index] = string.format("%d %s", index, each)
      end
      error(
        string.format(
          "%s has no variant %s, its variants are: %s",
          item.title or item.name,
          change.variant,
          table.concat(names, "; ")
        ),
        0
      )
    end
    -- NOTE: what PoB does when a variant is chosen in its list of them
    item.variant = chosen
    item:BuildAndParseRaw()
  end
  local name = item.title or item.name
  build.itemsTab:AddItem(item, true)
  slot:SetSelItemId(item.id)
  build.itemsTab:PopulateSlots()
  -- NOTE: PoB empties a slot that cannot hold the item, without a word, and
  -- what it takes is its own rule, so only what it did is reported
  if slot.selItemId ~= item.id then
    local fits = {}
    for _, each in ipairs(build.itemsTab.orderedSlots or {}) do
      local valid, fitting = pcall(
        build.itemsTab.IsItemValidForSlot,
        build.itemsTab,
        item,
        each.slotName
      )
      if valid and fitting and slotInUse(each) then
        fits[#fits + 1] = each.slotName
      end
    end
    local shown = {}
    for index = 1, math.min(#fits, 8) do
      shown[index] = fits[index]
    end
    error(
      string.format(
        "PoB does not take %s in %s. %s",
        name,
        change.slot,
        #fits == 0 and "No slot of this build takes it right now."
          or string.format(
            "The slots that take it are %s%s.",
            table.concat(shown, ", "),
            #fits > #shown and string.format(" and %d more", #fits - #shown)
              or ""
          )
      ),
      0
    )
  end
  local note = ""
  if not slotInUse(slot) then
    note = slot.nodeId
        and ", but its passive node is not taken, so it does " .. "nothing until it is"
      or ", but the item that holds the socket has none, so it does nothing"
  elseif slot.controls and slot.controls.activate and not slot.active then
    note =
      ", but it is not switched on, so it does nothing until `set_slot_active` does"
  end
  return string.format("put %s in %s%s", name, change.slot, note)
end

function changes.set_slot_active(change)
  local slot = slotNamed(change.slot)
  if not (slot.controls and slot.controls.activate) then
    error(
      string.format("%s has no switch, only flasks and charms do", change.slot),
      0
    )
  end
  slot.active = change.active
  slot.controls.activate.state = change.active
  build.itemsTab.activeItemSet[slot.slotName].active = change.active
  return string.format(
    "switched %s %s",
    change.slot,
    change.active and "on" or "off"
  )
end

function changes.set_weapon_set(change)
  local count = build.itemsTab:GetWeaponSetCount(
    build.calcsTab.mainEnv and build.calcsTab.mainEnv.modDB
  )
  if change.set < 1 or change.set > count then
    error(string.format("this build has weapon sets 1 to %d", count), 0)
  end
  build.itemsTab.activeItemSet.weaponSet = change.set
  return string.format("made weapon set %d the active one", change.set)
end

function changes.clear_slot(change)
  slotNamed(change.slot):SetSelItemId(0)
  build.itemsTab:PopulateSlots()
  return string.format("emptied %s", change.slot)
end

local function runeNamed(name)
  if data.itemMods.Runes[name] then
    return name, data.itemMods.Runes[name]
  end
  local wanted = tostring(name):lower()
  for each, rune in pairs(data.itemMods.Runes) do
    if each:lower() == wanted then
      return each, rune
    end
  end
  error(
    string.format(
      "there is no rune or soul core called %s, find one with lookup of kind "
        .. "rune",
      name
    ),
    0
  )
end

-- What PoB lets the item take in its sockets, which is what it shows in its
-- own list of runes for the item
local function runeFits(item, name)
  for _, rune in ipairs(build.itemsTab:GetValidRunesForItem(item)) do
    if rune.name == name then
      return true
    end
  end
  return false
end

-- A rune on the character itself, in one of the slots that the Martial
-- Artist's Runic Meridians gives. They are not items, so they take one rune.
local function setCharacterRune(change)
  local slot = build.itemsTab.runeSlots[change.slot]
  if #change.runes ~= 1 then
    error(string.format("%s takes exactly one rune", change.slot), 0)
  end
  -- NOTE: PoB keeps the slots and leaves them out of the calculation when the
  -- build cannot use them, so what is said here is what it will do
  recalculate()
  local note = characterRunesOn() and ""
    or ", which counts only when the build takes Runic Meridians"
  local wanted = tostring(change.runes[1]):lower()
  for _, rune in ipairs(slot.list) do
    if rune.name:lower() == wanted then
      build.itemsTab.activeItemSet[change.slot].runeName = rune.name
      slot:SelByValue(rune.name, "name")
      return string.format("socketed %s in %s%s", rune.name, change.slot, note)
    end
  end
  error(
    string.format(
      "%s cannot be socketed into %s, find the runes that can with lookup of "
        .. "kind rune, which have on_character set",
      change.runes[1],
      change.slot
    ),
    0
  )
end

function changes.set_runes(change)
  if build.itemsTab.runeSlots[change.slot] then
    return setCharacterRune(change)
  end
  local slot = slotNamed(change.slot)
  local current = build.itemsTab.items[slot.selItemId]
  if not current then
    error(string.format("there is no item in %s", change.slot), 0)
  end
  local item = new("Item"):Item(current.raw)
  local wanted = change.runes
  -- NOTE: PoB's own way to add a socket is to set the count, and it does not
  -- look at how many sockets the base can have
  if #wanted > item.itemSocketCount then
    item.itemSocketCount = #wanted
  end
  local runes = {}
  for index = 1, item.itemSocketCount do
    local name = wanted[index]
    if name == nil or tostring(name):lower() == "none" then
      runes[index] = "None"
    else
      local found = runeNamed(name)
      if not runeFits(item, found) then
        error(
          string.format(
            "%s cannot be socketed into %s",
            found,
            item.title or item.name
          ),
          0
        )
      end
      runes[index] = found
    end
  end
  item.runes = runes
  item:UpdateRunes()
  item:BuildAndParseRaw()
  build.itemsTab:AddItem(item, true)
  slot:SetSelItemId(item.id)
  build.itemsTab:PopulateSlots()
  return string.format(
    "socketed %s in %s",
    table.concat(runes, ", "),
    change.slot
  )
end

function changes.set_config(change)
  local option = configOptionNamed(change.name)
  local value = change.value
  if option.kind == "toggle" then
    if type(value) ~= "boolean" then
      error(
        string.format("%s is a switch, so give true or false", option.name),
        0
      )
    end
  elseif option.kind == "number" then
    if type(value) ~= "number" then
      error(string.format("%s is a number", option.name), 0)
    end
  elseif option.kind == "choice" then
    local chosen
    for _, choice in ipairs(option.choices) do
      local same = tostring(value):lower()
      if choice.value:lower() == same or choice.label:lower() == same then
        chosen = choice.value
      end
    end
    if not chosen then
      local values = {}
      for _, choice in ipairs(option.choices) do
        values[#values + 1] = choice.value
      end
      error(
        string.format(
          "%s is one of %s",
          option.name,
          table.concat(values, ", ")
        ),
        0
      )
    end
    value = chosen
  end
  build.configTab.input[option.name] = value
  build.configTab:BuildModList()
  return string.format("set %s to %s", option.name, tostring(value))
end
