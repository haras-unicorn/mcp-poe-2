-- The changes of the passive tree, the class and the level.

local api, lib = ...

local from = lib.from
local nodeNamed = lib.nodeNamed
local weaponSetCount = lib.weaponSetCount

local changes = {}
lib.changes = changes

-- What the node is set to, when it has a choice. PoB has the choices, and
-- changes only the ones it lists as open.
local function chooseFor(node, wanted)
  local spec = build.spec
  local treeNode = spec.tree.nodes[node.id]
  local wantedName = tostring(wanted):lower()
  if treeNode.isAttribute then
    local open = spec:GetUnlockedAttributeListForNodeId(node.id)
    for _, name in ipairs(open) do
      if name:lower() == wantedName then
        local index = spec:GetAttributeIndexForNodeId(node.id, name)
        spec:SwitchAttributeNode(node.id, index)
        spec.attributeIndex = index
        return name
      end
    end
    error(
      string.format(
        "%s can be %s",
        node.name,
        #open > 0 and table.concat(open, ", ") or "nothing now"
      ),
      0
    )
  end
  if treeNode.isMultipleChoiceVariant then
    local names = {}
    for _, option in ipairs(treeNode.options) do
      names[#names + 1] = option.name
      if option.name:lower() == wantedName then
        spec:SwitchVariantNode(node.id, option.effectId)
        return option.name
      end
    end
    error(
      string.format("%s can be %s", node.name, table.concat(names, ", ")),
      0
    )
  end
  error(string.format("%s has nothing to choose", node.name), 0)
end

function changes.allocate_node(change)
  local node = nodeNamed(change.node)
  if node.alloc then
    error(string.format("%s is already taken", node.name), 0)
  end
  local set = change.weapon_set
  if set then
    local count = weaponSetCount()
    if set < 1 or set > count then
      error(
        string.format(
          "there are %d weapon sets, so weapon_set is from 1 to %d",
          count,
          count
        ),
        0
      )
    end
  end
  if not node.path then
    error(
      string.format("%s cannot be reached from the passives taken", node.name),
      0
    )
  end
  local spec = build.spec
  local chosen = change.choice and chooseFor(node, change.choice)
  node = spec.nodes[node.id]
  local before = spec:CountAllocNodes()
  local previous = spec.allocMode
  spec.allocMode = set or 0
  local taken, problem = pcall(spec.AllocNode, spec, node)
  spec.allocMode = previous
  if not taken then
    error(problem, 0)
  end
  -- NOTE: PoB takes a keystone, a socket or an ascendancy node for every
  -- weapon set whatever was asked, so what it did is what is said
  local mode = spec.nodes[node.id].allocMode or 0
  return string.format(
    "took %s%s%s, which cost %d passive points",
    node.name,
    chosen and " as " .. chosen or "",
    mode > 0 and string.format(" for weapon set %d", mode) or "",
    spec:CountAllocNodes() - before
  )
end

function changes.set_node_choice(change)
  local node = nodeNamed(change.node)
  if not node.alloc then
    error(
      string.format("%s is not taken, so take it with a choice", node.name),
      0
    )
  end
  local chosen = chooseFor(node, change.choice)
  build.spec:BuildAllDependsAndPaths()
  return string.format("set %s to %s", node.name, chosen)
end

function changes.set_tree_version(change)
  local wanted = change.version or latestTreeVersion
  local known = false
  for _, version in ipairs(treeVersionList) do
    known = known or version == wanted
  end
  if not known then
    error(
      string.format(
        "there is no passive tree version %s, the versions are %s",
        wanted,
        table.concat(treeVersionList, ", ")
      ),
      0
    )
  end
  local before = build.spec:CountAllocNodes()
  if change.all then
    build.treeTab:ConvertAllToVersion(wanted)
  else
    build.treeTab:ConvertToVersion(wanted, true, false)
  end
  return string.format(
    "moved %s to the passive tree %s, and %d of its %d passive points are taken",
    change.all and "every tree" or "the tree",
    wanted,
    build.spec:CountAllocNodes(),
    before
  )
end

function changes.deallocate_node(change)
  local node = nodeNamed(change.node)
  if not node.alloc then
    error(string.format("%s is not taken", node.name), 0)
  end
  local before = build.spec:CountAllocNodes()
  build.spec:DeallocNode(node)
  return string.format(
    "dropped %s, which freed %d passive points",
    node.name,
    before - build.spec:CountAllocNodes()
  )
end

function changes.set_ascendancy(change)
  local classes = build.spec.curClass.classes
  for id = 0, #classes do
    if classes[id].name:lower() == tostring(change.name):lower() then
      build.spec:SelectAscendClass(id)
      return string.format("chose the ascendancy %s", classes[id].name)
    end
  end
  error(
    string.format(
      "%s has no ascendancy %s",
      build.spec.curClassName,
      change.name
    ),
    0
  )
end

function changes.set_class(change)
  local wanted = tostring(change.name):lower()
  local names = {}
  for id, class in pairs(build.spec.tree.classes) do
    names[#names + 1] = class.name
    if class.name:lower() == wanted then
      local before = build.spec:CountAllocNodes()
      build.spec:SelectClass(id)
      return string.format(
        "chose the class %s, with no ascendancy, and %d passive points are left "
          .. "of the %d before",
        class.name,
        build.spec:CountAllocNodes(),
        before
      )
    end
  end
  table.sort(names)
  error(
    string.format(
      "there is no class %s, the classes are %s",
      change.name,
      table.concat(names, ", ")
    ),
    0
  )
end

function changes.set_level(change)
  build.characterLevel = change.level
  build.characterLevelAutoMode = false
  return string.format("set the level to %d", change.level)
end
