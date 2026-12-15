-- What the build does with one skill, and how PoB worked it out.

local api, lib = ...

local gemIn = lib.gemIn
local groupNumbered = lib.groupNumbered
local integer = lib.integer
local mainSkillName = lib.mainSkillName
local plain = lib.plain
local recalculate = lib.recalculate

-- What the build does with one skill, and how PoB worked it out. PoB only
-- breaks down its main skill, so another skill group is made the main one
-- while it is read, and the build is put back as it was.
function api.dps(skill, stat)
  local before = build.mainSocketGroup
  local wanted = before
  if skill then
    local number = tonumber(skill)
    if number then
      groupNumbered(number)
      wanted = number
    else
      local found = {}
      for index, group in ipairs(build.skillsTab.socketGroupList) do
        if gemIn(group, skill) then
          found[#found + 1] = index
        end
      end
      if #found == 0 then
        error(string.format("no skill group has a gem called %s", skill), 0)
      end
      if #found > 1 then
        error(
          string.format(
            "%s is in the skill groups %s, so name the group by its number",
            skill,
            table.concat(found, ", ")
          ),
          0
        )
      end
      wanted = found[1]
    end
  end
  if wanted ~= before then
    build.mainSocketGroup = wanted
    recalculate()
  end
  local read, result = pcall(function()
    local env = build.calcsTab.mainEnv
    local skills = {}
    for _, entry in ipairs(build.calcsTab.mainOutput.SkillDPS or {}) do
      skills[#skills + 1] = {
        name = plain(entry.name),
        dps = entry.dps,
        count = entry.count,
      }
    end
    table.sort(skills, function(left, right)
      local a, b = left.dps * left.count, right.dps * right.count
      if a ~= b then
        return a > b
      end
      return left.name < right.name
    end)
    local lines
    if stat then
      lines = {}
      local source, name = env.player.breakdown, stat
      if stat:sub(1, 7) == "Minion." then
        source = env.minion and env.minion.breakdown
        name = stat:sub(8)
      end
      local list = source and source[name]
      -- NOTE: some breakdowns also hold tables that lay out a grid, and the
      -- lines say the same in words
      for _, line in ipairs(type(list) == "table" and list or {}) do
        if type(line) == "string" then
          lines[#lines + 1] = plain(line)
        end
      end
    end
    return {
      group = integer(wanted),
      skill = mainSkillName(),
      skills = skills,
      stats = api.stats(),
      breakdown = lines,
    }
  end)
  if wanted ~= before then
    build.mainSocketGroup = before
    recalculate()
  end
  if not read then
    error(result, 0)
  end
  return result
end
