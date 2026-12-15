-- The build as a whole: loading it, its skill groups, item sets and the
-- summary, the warnings and the stats.

local api, lib = ...

local blank = lib.blank
local integer = lib.integer
local plain = lib.plain

-- NOTE: `lib.calculator` is PoB's calculator for trying things out, which is
-- made for the build as it is, so it is thrown away whenever the build changes

function api.versions()
  return {
    tree_versions = treeVersionList,
    latest_tree_version = latestTreeVersion,
  }
end

function api.load(xml)
  lib.calculator = nil
  loadBuildFromXML(xml, "mcp-poe-2")
end

function api.new_build()
  lib.calculator = nil
  newBuild()
end

local function mainSkillName()
  local found, name = pcall(function()
    return build.calcsTab.mainEnv.player.mainSkill.activeEffect.grantedEffect.name
  end)
  return found and blank(name) or nil
end
lib.mainSkillName = mainSkillName

local function minionName(gem)
  local id = gem.skillMinion
  if not id then
    return nil
  end
  local minion = data.spectres[id] or data.minions[id]
  return minion and blank(minion.name) or id
end

-- The skills of the minion that a gem summons, in the order PoB numbers them.
-- They exist once PoB has calculated, and only for gems that are turned on.
local function minionSkillsOf(instance)
  local env = build.calcsTab.mainEnv
  local skills = env and env.player and env.player.activeSkillList or {}
  for _, skill in ipairs(skills) do
    local effect = skill.activeEffect
    if effect and effect.srcInstance == instance and skill.minion then
      local names = {}
      for index, each in ipairs(skill.minion.activeSkillList or {}) do
        names[index] = each.activeEffect.grantedEffect.name
      end
      return names
    end
  end
  return nil
end
lib.minionSkillsOf = minionSkillsOf

-- The skill a gem gives, as PoB shows it in the group, which is where the
-- options of the skill are. Supports give none.
local function effectOf(group, instance)
  for _, skill in ipairs(group.displaySkillList or {}) do
    local effect = skill.activeEffect
    if effect and effect.srcInstance == instance then
      return effect
    end
  end
  return nil
end
lib.effectOf = effectOf

-- The names of the sets of stats a skill has, when it has several
local function labelsOf(list, label)
  local names = {}
  if type(list) == "table" and #list > 1 then
    for index, each in ipairs(list) do
      names[index] = blank(each[label]) or tostring(index)
    end
  end
  return names
end
lib.labelsOf = labelsOf

local function gemSlots(group)
  local gems = {}
  for _, gem in ipairs(group.gemList or {}) do
    local skills = minionSkillsOf(gem) or {}
    local effect = effectOf(group, gem)
    local granted = effect and effect.grantedEffect
    local statSets = labelsOf(granted and granted.statSets, "label")
    local chosenSet = granted and gem.statSet and gem.statSet[granted.id]
    gems[#gems + 1] = {
      stat_sets = statSets,
      stat_set = #statSets > 0 and (integer(chosenSet) or 1) or nil,
      stages = integer(gem.skillStageCount),
      mines = integer(gem.skillMineCount),
      name = gem.nameSpec or "?",
      level = integer(gem.level),
      quality = integer(gem.quality),
      enabled = gem.enabled ~= false,
      minion = minionName(gem),
      minion_skills = skills,
      minion_skill = #skills > 0 and integer(gem.skillMinionSkill) or nil,
    }
  end
  return gems
end

local function weaponSetCount()
  return build.itemsTab:GetWeaponSetCount()
end
lib.weaponSetCount = weaponSetCount

local function groupWeaponSets(group)
  local sets = {}
  for set = 1, weaponSetCount() do
    if group["set" .. set] ~= false then
      sets[#sets + 1] = set
    end
  end
  return sets
end

local function skillGroups()
  local groups = {}
  for index, group in ipairs(build.skillsTab.socketGroupList or {}) do
    groups[#groups + 1] = {
      index = index,
      label = blank(group.label),
      is_main = index == build.mainSocketGroup,
      enabled = group.enabled ~= false,
      include_in_full_dps = group.includeInFullDPS == true,
      main_skill = integer(group.mainActiveSkill),
      weapon_sets = groupWeaponSets(group),
      gems = gemSlots(group),
    }
  end
  return groups
end

-- The passive points each weapon set holds, which are counted on their own
local function weaponSetPoints()
  local counts = { build.spec:CountAllocNodes() }
  local points = {}
  for set = 1, weaponSetCount() do
    points[set] = integer(counts[4 + set]) or 0
  end
  return points
end

local function nextId(sets)
  local highest = 0
  for id in pairs(sets) do
    highest = math.max(highest, id)
  end
  return highest + 1
end

-- A build can hold several sets of what PoB keeps one of at a time: items,
-- skills, configuration and passive trees. Each kind is described the same
-- way, by the ids of its sets in order and the way PoB changes them.
local setKinds = {
  item = {
    ids = function()
      return build.itemsTab.itemSetOrderList
    end,
    title = function(id)
      return build.itemsTab.itemSets[id].title
    end,
    active = function()
      return build.itemsTab.activeItemSetId
    end,
    activate = function(id)
      build.itemsTab:SetActiveItemSet(id, true)
    end,
    rename = function(id, title)
      build.itemsTab:RenameItemSet(id, title)
    end,
    new = function(title)
      build.itemsTab:NewItemSet(nextId(build.itemsTab.itemSets), title)
    end,
    copy = function(id, title)
      build.itemsTab:CopyItemSet(id, title)
    end,
    delete = function(id, position)
      build.itemsTab:DeleteItemSet(id, position)
    end,
  },
  skill = {
    ids = function()
      return build.skillsTab.skillSetOrderList
    end,
    title = function(id)
      return build.skillsTab.skillSets[id].title
    end,
    active = function()
      return build.skillsTab.activeSkillSetId
    end,
    activate = function(id)
      build.skillsTab:SetActiveSkillSet(id, true)
    end,
    rename = function(id, title)
      build.skillsTab:RenameSkillSet(id, title)
    end,
    new = function(title)
      build.skillsTab:NewSkillSet(nextId(build.skillsTab.skillSets), title)
    end,
    copy = function(id, title)
      build.skillsTab:CopySkillSet(id, title)
    end,
    delete = function(id, position)
      build.skillsTab:DeleteSkillSet(id, position)
    end,
  },
  config = {
    ids = function()
      return build.configTab.configSetOrderList
    end,
    title = function(id)
      return build.configTab.configSets[id].title
    end,
    active = function()
      return build.configTab.activeConfigSetId
    end,
    activate = function(id)
      build.configTab:SetActiveConfigSet(id, nil, true)
    end,
    rename = function(id, title)
      build.configTab:RenameConfigSet(id, title)
    end,
    new = function(title)
      build.configTab:NewConfigSet(nextId(build.configTab.configSets), title)
    end,
    copy = function(id, title)
      build.configTab:CopyConfigSet(id, title)
    end,
    delete = function(id, position)
      build.configTab:DeleteConfigSet(id, position)
    end,
  },
  tree = {
    ids = function()
      local ids = {}
      for index = 1, #build.treeTab.specList do
        ids[index] = index
      end
      return ids
    end,
    title = function(id)
      return build.treeTab.specList[id].title
    end,
    active = function()
      return build.treeTab.activeSpec
    end,
    activate = function(id)
      build.treeTab:SetActiveSpec(id, true)
    end,
    rename = function(id, title)
      build.treeTab.specList[id].title = title
    end,
    new = function(title)
      build.treeTab:CopyTree(build.treeTab.activeSpec, title)
    end,
    copy = function(id, title)
      build.treeTab:CopyTree(id, title)
    end,
    delete = function(id)
      table.remove(build.treeTab.specList, id)
    end,
  },
}
lib.setKinds = setKinds

local function buildSets()
  local sets = {}
  for _, kind in ipairs({ "item", "skill", "config", "tree" }) do
    local set = setKinds[kind]
    local active = set.active()
    for index, id in ipairs(set.ids()) do
      sets[#sets + 1] = {
        kind = kind,
        index = index,
        title = blank(set.title(id)),
        active = id == active,
        tree_version = kind == "tree"
            and build.treeTab.specList[id].treeVersion
          or nil,
      }
    end
  end
  return sets
end

local function mainMinionName()
  local found, name = pcall(function()
    return build.calcsTab.mainEnv.minion.minionData.name
  end)
  return found and blank(name) or nil
end

local function equipment()
  local equipped = {}
  for _, slot in ipairs(build.itemsTab.orderedSlots or {}) do
    local item = build.itemsTab.items[slot.selItemId]
    if item then
      equipped[#equipped + 1] = {
        slot = slot.slotName,
        name = item.title or item.name or "?",
        base = blank(item.baseName),
        rarity = blank(item.rarity),
      }
    end
  end
  return equipped
end

function api.describe()
  local spec = build.spec
  local ascendancy = spec.curAscendClassName
  return {
    class = spec.curClassName,
    ascendancy = ascendancy ~= "None" and blank(ascendancy) or nil,
    level = integer(build.characterLevel),
    tree_version = spec.treeVersion,
    allocated_nodes = integer((spec:CountAllocNodes())),
    weapon_set = integer(build.itemsTab.activeItemSet.weaponSet) or 1,
    weapon_set_nodes = weaponSetPoints(),
    sets = buildSets(),
    main_skill = mainSkillName(),
    minion = mainMinionName(),
    skills = skillGroups(),
    equipment = equipment(),
  }
end

-- What PoB itself warns about, which are the lines of the box under its stats:
-- a requirement the character does not meet, a skill it cannot pay for, too
-- many points. PoB makes them again with every frame, and the order of some
-- is that of a hash, so they are sorted.
function api.warnings()
  local lines = {}
  for _, line in ipairs(build.controls.warnings.lines) do
    lines[#lines + 1] = plain(line)
  end
  table.sort(lines)
  return lines
end

function api.stats()
  local stats = {}
  for name, value in pairs(build.calcsTab.mainOutput) do
    local finite = type(value) == "number"
      and value == value
      and value ~= math.huge
      and value ~= -math.huge
    if finite then
      stats[name] = value
    end
  end
  -- NOTE: what the minion of the main skill does is calculated apart, and
  -- comes with the rest as `Minion.<stat>`
  local minion = build.calcsTab.mainOutput.Minion
  for name, value in pairs(type(minion) == "table" and minion or {}) do
    local finite = type(value) == "number"
      and value == value
      and value ~= math.huge
      and value ~= -math.huge
    if finite then
      stats["Minion." .. name] = value
    end
  end
  return stats
end
