-- The changes of skill groups and gems, and of the sets of items, skills and
-- passives.

local api, lib = ...

local changes = lib.changes
local from = lib.from
local gemIn = lib.gemIn
local groupNumbered = lib.groupNumbered
local setGem = lib.setGem
local setKinds = lib.setKinds
local weaponSetCount = lib.weaponSetCount

function changes.set_gem(change)
  local group = groupNumbered(change.group)
  local instance = setGem(group, change)
  return string.format(
    "%s is level %d in group %d",
    instance.nameSpec,
    instance.level,
    change.group
  )
end

function changes.remove_gem(change)
  local group = groupNumbered(change.group)
  local index = gemIn(group, change.gem)
  if not index then
    error(string.format("group %d has no %s", change.group, change.gem), 0)
  end
  table.remove(group.gemList, index)
  build.skillsTab:ProcessSocketGroup(group)
  return string.format("took %s out of group %d", change.gem, change.group)
end

function changes.add_group(change)
  local group = { label = change.label or "", enabled = true, gemList = {} }
  local list = build.skillsTab.socketGroupList
  list[#list + 1] = group
  for _, name in ipairs(change.gems or {}) do
    setGem(group, { gem = name })
  end
  return string.format("added skill group %d", #list)
end

function changes.remove_group(change)
  groupNumbered(change.group)
  table.remove(build.skillsTab.socketGroupList, change.group)
  local main = build.mainSocketGroup
  local count = #build.skillsTab.socketGroupList
  build.mainSocketGroup = math.max(1, math.min(main, count))
  return string.format("removed skill group %d", change.group)
end

function changes.set_group(change)
  local group = groupNumbered(change.group)
  local made = {}
  if change.label ~= nil then
    group.label = change.label
    made[#made + 1] = "named it " .. change.label
  end
  if change.enabled ~= nil then
    group.enabled = change.enabled
    made[#made + 1] = change.enabled and "turned it on" or "turned it off"
  end
  if change.include_in_full_dps ~= nil then
    group.includeInFullDPS = change.include_in_full_dps
    made[#made + 1] = change.include_in_full_dps and "included it in Full DPS"
      or "left it out of Full DPS"
  end
  if change.main_skill ~= nil then
    build.skillsTab:ProcessSocketGroup(group)
    local count = #(group.displaySkillList or {})
    if change.main_skill < 1 or change.main_skill > count then
      error(
        string.format(
          "group %d has %d skills, so main_skill is from 1 to %d",
          change.group,
          count,
          count
        ),
        0
      )
    end
    group.mainActiveSkill = change.main_skill
    group.mainActiveSkillCalcs = change.main_skill
    made[#made + 1] = "made skill " .. change.main_skill .. " its main one"
  end
  if change.weapon_sets ~= nil then
    local count = weaponSetCount()
    local wanted = {}
    for _, set in ipairs(change.weapon_sets) do
      if set < 1 or set > count then
        error(
          string.format(
            "there are %d weapon sets, so they are 1 to %d",
            count,
            count
          ),
          0
        )
      end
      wanted[set] = true
    end
    for set = 1, 3 do
      group["set" .. set] = wanted[set] == true
    end
    made[#made + 1] = "put it in weapon sets "
      .. table.concat(change.weapon_sets, ", ")
  end
  if #made == 0 then
    error("give something to change about the group", 0)
  end
  return string.format(
    "skill group %d: %s",
    change.group,
    table.concat(made, ", ")
  )
end

-- A set of a kind, by its title or by its number from 1
local function setNamed(kind, wanted)
  local set = setKinds[kind]
  local ids = set.ids()
  local number = tonumber(wanted)
  if number and ids[number] then
    return set, ids[number], number
  end
  local titles = {}
  for position, id in ipairs(ids) do
    local title = set.title(id) or ""
    titles[#titles + 1] = string.format("%d %s", position, title)
    if title:lower() == tostring(wanted):lower() then
      return set, id, position
    end
  end
  error(
    string.format(
      "there is no %s set %s, the sets are %s",
      kind,
      tostring(wanted),
      table.concat(titles, ", ")
    ),
    0
  )
end

-- A set of skills has its own groups, and the main one may not be there
local function keepMainGroup()
  local count = #build.skillsTab.socketGroupList
  build.mainSocketGroup = math.max(1, math.min(build.mainSocketGroup, count))
end

function changes.switch_set(change)
  local set, id, position = setNamed(change.kind, change.set)
  set.activate(id)
  keepMainGroup()
  return string.format(
    "switched to the %s set %d, %s",
    change.kind,
    position,
    set.title(id) or ""
  )
end

function changes.add_set(change)
  local set = setKinds[change.kind]
  if change.copy_of ~= nil then
    local _, id = setNamed(change.kind, change.copy_of)
    set.copy(id, change.title)
  else
    set.new(change.title)
  end
  return string.format(
    "added the %s set %d%s",
    change.kind,
    #set.ids(),
    change.copy_of ~= nil and ", a copy" or ""
  )
end

function changes.rename_set(change)
  local set, id, position = setNamed(change.kind, change.set)
  set.rename(id, change.title)
  return string.format(
    "named the %s set %d %s",
    change.kind,
    position,
    change.title
  )
end

function changes.remove_set(change)
  local set, id, position = setNamed(change.kind, change.set)
  if #set.ids() <= 1 then
    error(string.format("the build has only one %s set", change.kind), 0)
  end
  local active = set.active()
  set.delete(id, position)
  if change.kind == "tree" then
    if position < active then
      active = active - 1
    end
    set.activate(math.min(active, #set.ids()))
  elseif active == id then
    set.activate(set.ids()[1])
  end
  keepMainGroup()
  return string.format("removed the %s set %d", change.kind, position)
end

function changes.set_main_group(change)
  groupNumbered(change.group)
  build.mainSocketGroup = change.group
  return string.format("made skill group %d the main one", change.group)
end
