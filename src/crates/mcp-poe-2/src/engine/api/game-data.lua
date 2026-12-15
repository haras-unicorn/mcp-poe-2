-- What the game has, which the lookups of the server read: gems, passive
-- nodes, unique items, quests, areas, configuration options, ascendancies,
-- minions, runes, item bases and mods.

local api, lib = ...

local blank = lib.blank
local copyList = lib.copyList
local integer = lib.integer
local listed = lib.listed
local plain = lib.plain

function api.gems()
  local entries = {}
  for id, gem in pairs(data.gems) do
    if type(gem.name) == "string" then
      local tags = {}
      for tag in (gem.tagString or ""):gmatch("[^,%s][^,]*") do
        tags[#tags + 1] = tag
      end
      entries[#entries + 1] = {
        key = tostring(id),
        item = {
          name = gem.name,
          kind = blank(gem.gemType),
          tags = tags,
          strength = integer(gem.reqStr),
          dexterity = integer(gem.reqDex),
          intelligence = integer(gem.reqInt),
          max_level = integer(gem.naturalMaxLevel),
          description = gem.grantedEffect
            and blank(gem.grantedEffect.description),
        },
      }
    end
  end
  return listed(entries)
end

-- What a node can be set to, when it has a choice: an attribute node is one of
-- the attributes, and a few nodes have effects to choose from
local function choicesOf(node)
  local names = {}
  if node.isAttribute then
    for _, option in ipairs(node.options or {}) do
      names[#names + 1] = option.dn
    end
  elseif node.isMultipleChoiceVariant then
    for _, option in ipairs(node.options or {}) do
      names[#names + 1] = option.name
    end
  end
  return names
end
lib.choicesOf = choicesOf

-- NOTE: loading a tree changes the jewel radii that calculations read, so the
-- tree of the build in hand is loaded again afterwards
function api.nodes(treeVersion)
  local tree = main:LoadTree(treeVersion or latestTreeVersion)
  local entries = {}
  for id, node in pairs(tree.nodes) do
    if type(node.name) == "string" and not node.isProxy then
      entries[#entries + 1] = {
        key = id,
        item = {
          id = id,
          name = node.name,
          kind = blank(node.type),
          ascendancy = blank(node.ascendancyName),
          choices = choicesOf(node),
          stats = node.sd or {},
        },
      }
    end
  end
  main:LoadTree(build.spec.treeVersion)
  return listed(entries)
end

local function from(list, first)
  local rest = {}
  for index = first, #list do
    rest[#rest + 1] = list[index]
  end
  return rest
end
lib.from = from

function api.uniques()
  local entries = {}
  for category, texts in pairs(data.uniques) do
    for index, text in ipairs(type(texts) == "table" and texts or {}) do
      if type(text) == "string" then
        local lines = {}
        for line in text:gmatch("[^\r\n]+") do
          lines[#lines + 1] = line
        end
        if lines[1] then
          entries[#entries + 1] = {
            key = string.format("%s %08d", category, index),
            item = {
              name = lines[1],
              base = blank(lines[2]),
              category = category,
              lines = from(lines, 3),
            },
          }
        end
      end
    end
  end
  return listed(entries)
end

-- Options of a reward are lines of mods, written with a newline and a tab
-- between the mods that go together
local function choices(options)
  local lines = {}
  for index, option in ipairs(options or {}) do
    lines[index] = option:gsub("\n\t", "; ")
  end
  return lines
end
lib.choices = choices

-- NOTE: the order is the one PoB lists them in, which is the order of the
-- campaign, and not by name like the rest
function api.quests()
  local quests = {}
  for _, quest in ipairs(data.questRewards) do
    if type(quest.Area) == "string" then
      quests[#quests + 1] = {
        act = integer(quest.Act),
        area = quest.Area,
        area_level = integer(quest.AreaLevel),
        source = blank(quest.Info),
        reward = blank(quest.Stat),
        choices = choices(quest.Options),
        quest_points = integer(quest.questPoints),
      }
    end
  end
  return quests
end

function api.areas()
  local entries = {}
  for id, area in pairs(data.worldAreas) do
    if type(area.baseName) == "string" then
      entries[#entries + 1] = {
        key = tostring(id),
        item = {
          id = tostring(id),
          name = area.baseName,
          act = integer(area.act),
          level = integer(area.level),
          is_map = area.isMap == true,
          is_hideout = area.isHideout == true,
        },
      }
    end
  end
  return listed(entries)
end

local optionKinds = {
  check = "toggle",
  count = "number",
  integer = "number",
  float = "number",
  list = "choice",
  text = "text",
}

-- Every option of the configuration, in the order PoB shows them, with the
-- section it is under. The name is the one `modify` sets it by.
local configOptionList
local function configOptions()
  if configOptionList then
    return configOptionList
  end
  local section
  local options = {}
  for _, option in ipairs(LoadModule("Modules/ConfigOptions")) do
    if option.section then
      section = plain(option.section)
    elseif type(option.var) == "string" and option.label then
      local choices
      local default
      if option.type == "list" then
        choices = {}
        for index, choice in ipairs(option.list or {}) do
          choices[index] = {
            value = tostring(choice.val),
            label = plain(choice.label),
          }
        end
        local first = (option.list or {})[option.defaultIndex or 1]
        default = first and tostring(first.val) or nil
      elseif option.type == "check" then
        default = option.defaultState == true
      elseif type(option.defaultState) == "number" then
        default = option.defaultState
      end
      options[#options + 1] = {
        name = option.var,
        label = plain(option.label),
        section = section,
        kind = optionKinds[option.type] or tostring(option.type),
        choices = choices or {},
        default = default,
        description = type(option.tooltip) == "string" and blank(
          plain(option.tooltip)
        ) or nil,
      }
    end
  end
  configOptionList = options
  return options
end

function api.config_options()
  return configOptions()
end

local function configOptionNamed(name)
  local wanted = tostring(name):lower()
  for _, option in ipairs(configOptions()) do
    if option.name:lower() == wanted then
      return option
    end
  end
  error(
    string.format(
      "there is no configuration option called %s, find one with lookup of "
        .. "kind config",
      name
    ),
    0
  )
end
lib.configOptionNamed = configOptionNamed

-- The ascendancies of each class, with their nodes, in the latest tree
function api.ascendancies()
  local tree = main:LoadTree(latestTreeVersion)
  local entries = {}
  for _, class in pairs(tree.classes) do
    for ascendId, ascendancy in pairs(class.classes or {}) do
      if ascendId >= 1 then
        local nodes = {}
        for id, node in pairs(tree.nodes) do
          local belongs = node.ascendancyName == ascendancy.name
            and type(node.name) == "string"
            and not node.isProxy
            and node.type ~= "AscendClassStart"
          if belongs then
            nodes[#nodes + 1] = {
              key = id,
              item = {
                id = id,
                name = node.name,
                kind = blank(node.type),
                ascendancy = ascendancy.name,
                stats = node.sd or {},
              },
            }
          end
        end
        entries[#entries + 1] = {
          key = ascendancy.name,
          item = {
            name = ascendancy.name,
            class = class.name,
            nodes = listed(nodes),
          },
        }
      end
    end
  end
  main:LoadTree(build.spec.treeVersion)
  return listed(entries)
end

-- Everything that can be summoned: the minions that gems make, and the
-- monsters that the spectre and companion gems can take
function api.minions()
  local entries = {}
  for id, minion in pairs(data.minions) do
    if type(minion.name) == "string" then
      local skills = {}
      for _, skillId in ipairs(minion.skillList or {}) do
        local skill = data.skills[skillId]
        skills[#skills + 1] = skill and blank(skill.name) or skillId
      end
      local tamed = data.spectres[id] ~= nil
      entries[#entries + 1] = {
        key = tostring(id),
        item = {
          id = tostring(id),
          name = minion.name,
          kind = tamed and "spectre_or_companion" or "summoned",
          category = blank(minion.monsterCategory),
          tags = copyList(minion.monsterTags),
          skills = skills,
          locations = copyList(minion.spawnLocation),
          spectre_spirit = tamed and minion.spectreReservation or nil,
          companion_spirit = tamed and minion.companionReservation or nil,
          life_multiplier = minion.life,
          damage_multiplier = minion.damage,
          fire_resist = minion.fireResist,
          cold_resist = minion.coldResist,
          lightning_resist = minion.lightningResist,
          chaos_resist = minion.chaosResist,
        },
      }
    end
  end
  return listed(entries)
end

-- Runes, soul cores and the other things that are socketed into items, with
-- what each does in each kind of item
function api.runes()
  local entries = {}
  for name, bySlot in pairs(data.itemMods.Runes) do
    local slots = {}
    local kind, level, limit
    local onCharacter = false
    for slotType, mod in pairs(bySlot) do
      onCharacter = onCharacter
        or (mod.canSocketInChakraSlots and not mod.isSocketBound) == true
      kind = kind or blank(mod.type)
      level = math.max(level or 0, mod.levelReq or 0)
      limit = limit or mod.limit
      slots[#slots + 1] = {
        key = slotType,
        item = {
          name = slotType,
          lines = copyList(mod),
          bonded = copyList(mod.bonded),
        },
      }
    end
    entries[#entries + 1] = {
      key = name,
      item = {
        name = name,
        kind = kind,
        level_required = integer(level),
        limit = integer(limit),
        on_character = onCharacter,
        slots = listed(slots),
      },
    }
  end
  return listed(entries)
end

-- The kinds of item that items are made from, with what each starts with
function api.bases()
  local entries = {}
  for id, base in pairs(data.itemBases) do
    if not base.hidden and type(base.name) == "string" then
      local tags = {}
      for tag, on in pairs(base.tags or {}) do
        if on then
          tags[#tags + 1] = tag
        end
      end
      table.sort(tags)
      -- NOTE: what a base has depends on its kind, so what is there is listed
      -- by its name, and PoB's names are not changed
      local properties = {}
      for _, group in ipairs({ "armour", "weapon", "flask", "charm" }) do
        local values = type(base[group]) == "table" and base[group] or {}
        local keys = {}
        for key in pairs(values) do
          keys[#keys + 1] = key
        end
        table.sort(keys)
        for _, key in ipairs(keys) do
          properties[#properties + 1] =
            string.format("%s %s: %s", group, key, tostring(values[key]))
        end
      end
      local req = base.req or {}
      entries[#entries + 1] = {
        key = id,
        item = {
          name = base.name,
          kind = blank(base.type),
          subtype = blank(base.subType),
          tags = tags,
          level_required = integer(req.level),
          strength = integer(req.str),
          dexterity = integer(req.dex),
          intelligence = integer(req.int),
          implicits = copyList(base.implicitLines),
          properties = properties,
          socket_limit = integer(base.socketLimit),
        },
      }
    end
  end
  return listed(entries)
end

-- The sources of the mods that items can get, in the order they are listed
local affixSources =
  { "Item", "Jewel", "Flask", "Charm", "Corruption", "Desecrated" }

-- The mods that items can get. A mod can only come up on an item that has one
-- of the tags in `spawn_on`, which the bases list.
function api.affixes()
  local entries = {}
  for _, source in ipairs(affixSources) do
    for id, mod in pairs(data.itemMods[source] or {}) do
      local spawn = {}
      for index, tag in ipairs(mod.weightKey or {}) do
        if (mod.weightVal[index] or 0) > 0 then
          spawn[#spawn + 1] = tag
        end
      end
      entries[#entries + 1] = {
        key = source .. "|" .. id,
        item = {
          id = id,
          name = blank(mod.affix) or id,
          source = source,
          kind = blank(mod.type),
          group = blank(mod.group),
          level = integer(mod.level),
          tags = copyList(mod.modTags),
          spawn_on = spawn,
          lines = copyList(mod),
        },
      }
    end
  end
  return listed(entries)
end
