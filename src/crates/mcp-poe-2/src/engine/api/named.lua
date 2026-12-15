-- Finding what a change names: a node, a gem, a skill group, a slot or a
-- minion, and the setters of a gem that need them.

local api, lib = ...

local blank = lib.blank
local choices = lib.choices
local effectOf = lib.effectOf
local labelsOf = lib.labelsOf
local minionSkillsOf = lib.minionSkillsOf
local slotInUse = lib.slotInUse

-- The places a change is made in, named the way the tools name them
local function nodeNamed(name)
  local nodes = build.spec.nodes
  local id = tonumber(name)
  if id and nodes[id] then
    return nodes[id]
  end
  local wanted = tostring(name):lower()
  local found = {}
  for _, node in pairs(nodes) do
    local named = type(node.name) == "string" and node.name:lower() == wanted
    if named and not node.isProxy then
      found[#found + 1] = node
    end
  end
  table.sort(found, function(left, right)
    return left.id < right.id
  end)
  if #found == 0 then
    error(string.format("there is no passive called %s", name), 0)
  end
  if #found > 1 then
    local ids = {}
    for index = 1, math.min(#found, 10) do
      ids[index] = tostring(found[index].id)
    end
    error(
      string.format(
        "%d passives are called %s, so give the id of one, such as %s",
        #found,
        name,
        table.concat(ids, ", ")
      ),
      0
    )
  end
  return found[1]
end
lib.nodeNamed = nodeNamed

local function gemNamed(name)
  local wanted = tostring(name):lower()
  for id, gem in pairs(data.gems) do
    if type(gem.name) == "string" and gem.name:lower() == wanted then
      return id, gem
    end
  end
  error(string.format("there is no gem called %s", name), 0)
end
lib.gemNamed = gemNamed

local function groupNumbered(number)
  local group = build.skillsTab.socketGroupList[number]
  if not group then
    error(string.format("there is no skill group %s", tostring(number)), 0)
  end
  return group
end
lib.groupNumbered = groupNumbered

local function gemIn(group, name)
  local wanted = tostring(name):lower()
  for index, gem in ipairs(group.gemList) do
    if (gem.nameSpec or ""):lower() == wanted then
      return index, gem
    end
  end
  return nil
end
lib.gemIn = gemIn

local function slotNamed(name)
  local slot = build.itemsTab.slots[name]
  if not slot then
    local known = {}
    for _, each in ipairs(build.itemsTab.orderedSlots or {}) do
      if slotInUse(each) then
        known[#known + 1] = each.slotName
      end
    end
    error(
      string.format(
        "there is no slot called %s, the slots are %s",
        name,
        table.concat(known, ", ")
      ),
      0
    )
  end
  return slot
end
lib.slotNamed = slotNamed

local function uniqueText(name)
  local wanted = tostring(name):lower()
  for _, texts in pairs(data.uniques) do
    for _, text in ipairs(type(texts) == "table" and texts or {}) do
      local first = type(text) == "string" and text:match("^[^\r\n]+")
      if first and first:lower() == wanted then
        return "Rarity: UNIQUE\n" .. text
      end
    end
  end
  error(string.format("there is no unique item called %s", name), 0)
end
lib.uniqueText = uniqueText

-- The spectre or companion monsters are all in one list, which is the list
-- of spectres, and the build keeps the ones it has used
local function minionNamed(name)
  local wanted = tostring(name):lower()
  local found = {}
  for id, minion in pairs(data.spectres) do
    local named = type(minion.name) == "string"
      and minion.name:lower() == wanted
    if id == name or named then
      found[#found + 1] = id
    end
  end
  table.sort(found)
  if #found == 0 then
    error(
      string.format(
        "there is no spectre or companion called %s, find one with lookup of "
          .. "kind minion",
        name
      ),
      0
    )
  end
  if #found > 1 then
    error(
      string.format(
        "several are called %s, so give the id of one: %s",
        name,
        table.concat(found, ", ")
      ),
      0
    )
  end
  return found[1]
end

-- Some gems make one of several minions, and the gem says which
local function minionAmong(instance, name)
  local gem = instance.gemData or data.gems[instance.gemId] or {}
  local choices = gem.grantedEffect and gem.grantedEffect.minionList or {}
  local wanted = tostring(name):lower()
  local names = {}
  for _, id in ipairs(choices) do
    local minion = data.minions[id]
    local each = minion and blank(minion.name) or id
    names[#names + 1] = each
    if id:lower() == wanted or each:lower() == wanted then
      return id
    end
  end
  if #choices == 0 then
    error(
      string.format(
        "%s makes no minion that PoB calculates, so it takes none",
        instance.nameSpec
      ),
      0
    )
  end
  error(
    string.format(
      "%s makes %s",
      instance.nameSpec,
      #choices == 1 and names[1] .. " only"
        or "one of " .. table.concat(names, ", ")
    ),
    0
  )
end

local function chooseMinion(instance, name)
  local list
  if instance.nameSpec == "Summon Spectre" then
    list = build.spectreList
  elseif instance.nameSpec == "Tamed Companion" then
    list = build.beastList
  else
    local id = minionAmong(instance, name)
    instance.skillMinion = id
    instance.skillMinionCalcs = id
    return
  end
  local id = minionNamed(name)
  local known = false
  for _, each in ipairs(list) do
    known = known or each == id
  end
  if not known then
    list[#list + 1] = id
  end
  instance.skillMinion = id
  instance.skillMinionCalcs = id
end

-- Calculate again now, which is the only way to learn what a change did to
-- things that PoB works out while it calculates, such as a minion's skills
local function recalculate()
  build.modFlag = true
  build.buildFlag = true
  runCallback("OnFrame")
end
lib.recalculate = recalculate

-- Which of the skills of a gem's minion it uses, by name or by number
local function chooseMinionSkill(instance, wanted)
  recalculate()
  local names = minionSkillsOf(instance)
  if not names then
    error(
      string.format(
        "%s has no minion with skills, because it makes none or is turned off",
        instance.nameSpec
      ),
      0
    )
  end
  local index = tonumber(wanted)
  if not index then
    for position, name in ipairs(names) do
      if not index and name:lower() == tostring(wanted):lower() then
        index = position
      end
    end
  end
  if not (index and names[index]) then
    error(
      string.format(
        "the minion has no skill %s, its skills are %s",
        tostring(wanted),
        table.concat(names, ", ")
      ),
      0
    )
  end
  instance.skillMinionSkill = index
  instance.skillMinionSkillCalcs = index
end

-- One of the names, given by name or by number from 1
local function picked(names, wanted, what)
  local index = tonumber(wanted)
  if not index then
    for position, name in ipairs(names) do
      if not index and name:lower() == tostring(wanted):lower() then
        index = position
      end
    end
  end
  if not (index and names[index]) then
    error(
      string.format(
        "there is no %s %s, they are %s",
        what,
        tostring(wanted),
        table.concat(names, ", ")
      ),
      0
    )
  end
  return index
end

-- The options of a skill that PoB shows under the main skill: which set of
-- stats it uses, and how many stages or mines it has
local function setSkillOptions(group, instance, spec)
  if spec.stat_set ~= nil then
    local effect = effectOf(group, instance)
    local granted = effect and effect.grantedEffect
    if not granted then
      error(
        string.format("%s gives no skill with options", instance.nameSpec),
        0
      )
    end
    local index = picked(
      labelsOf(granted.statSets, "label"),
      spec.stat_set,
      "set of stats of " .. instance.nameSpec
    )
    instance.statSet = instance.statSet or {}
    instance.statSetCalcs = instance.statSetCalcs or {}
    instance.statSet[granted.id] = index
    instance.statSetCalcs[granted.id] = index
  end
  if spec.stages ~= nil then
    instance.skillStageCount = spec.stages
    instance.skillStageCountCalcs = spec.stages
  end
  if spec.mines ~= nil then
    instance.skillMineCount = spec.mines
    instance.skillMineCountCalcs = spec.mines
  end
end

local function setGem(group, spec)
  local _, existing = gemIn(group, spec.gem)
  local id, gem = gemNamed(spec.gem)
  local instance = existing
    or {
      gemId = id,
      nameSpec = gem.name,
      level = gem.naturalMaxLevel,
      quality = 0,
      enabled = true,
      count = 1,
      enableGlobal1 = true,
    }
  if spec.level then
    instance.level = spec.level
  end
  if spec.quality then
    instance.quality = spec.quality
  end
  if spec.enabled ~= nil then
    instance.enabled = spec.enabled
  end
  if spec.minion then
    chooseMinion(instance, spec.minion)
  end
  if not existing then
    group.gemList[#group.gemList + 1] = instance
  end
  build.skillsTab:ProcessSocketGroup(group)
  if spec.minion_skill ~= nil then
    chooseMinionSkill(instance, spec.minion_skill)
  end
  setSkillOptions(group, instance, spec)
  return instance
end
lib.setGem = setGem
