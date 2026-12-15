-- What each passive node or item is worth to the build.

local api, lib = ...

local blank = lib.blank
local integer = lib.integer
local listed = lib.listed

local function powerKey(env, node)
  local key =
    string.format("%s|%s|%s", node.modKey, node.type, node.ascendancyName or "")
  for index, radius in ipairs(env.radiusJewelList) do
    if radius.nodes[node.id] then
      key = key .. "|" .. index
    end
  end
  return key
end

-- A stat of the minion is named `Minion.<stat>`
local function statOf(output, stat)
  local minion = stat:match("^Minion%.(.+)$")
  if minion then
    return type(output.Minion) == "table" and output.Minion[minion] or nil
  end
  return output[stat]
end
lib.statOf = statOf

-- What each passive does to one stat, as PoB's power report works it out: how
-- much the stat would change if the node were taken, or if it were dropped.
-- Nodes further than `reach` points from the ones taken are left out.
function api.power(stat, reach)
  local calculate, base = build.calcsTab:GetMiscCalculator()
  base = { [stat] = statOf(base, stat) }
  if type(base[stat]) ~= "number" then
    error(string.format("PoB calculates no stat called %s", stat), 0)
  end
  local fullDps = stat == "FullDPS"
  local env = build.calcsTab.mainEnv
  local cache = {}
  local entries = {}
  for id, node in pairs(build.spec.nodes) do
    local counts = node.modKey ~= ""
      and type(node.name) == "string"
      and not node.isProxy
      and node.type ~= "ClassStart"
      and not env.grantedPassives[id]
    if counts then
      local distance = node.alloc and 0 or node.pathDist
      local reachable = node.alloc
        or (node.path and distance and distance <= reach)
      if reachable then
        local key = powerKey(env, node)
          .. (node.alloc and "|dropped" or "|taken")
        if not cache[key] then
          local override = node.alloc and { removeNodes = { [node] = true } }
            or { addNodes = { [node] = true } }
          cache[key] = statOf(calculate(override, fullDps), stat) or 0
        end
        entries[#entries + 1] = {
          key = id,
          item = {
            id = id,
            name = node.name,
            kind = blank(node.type),
            ascendancy = blank(node.ascendancyName),
            taken = node.alloc == true,
            points = integer(distance),
            change = cache[key] - base[stat],
            stats = node.sd or {},
          },
        }
      end
    end
  end
  return { base = base[stat], nodes = listed(entries) }
end
