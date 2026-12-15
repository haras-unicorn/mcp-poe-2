-- Making a list of changes, one after the other.

local api, lib = ...

local changes = lib.changes

-- Make the changes in the order they are listed, and say what each did. A
-- change that cannot be made stops the lot, and the build in PoB is left
-- half changed, so the caller has to load a build again before it uses PoB.
function api.modify(list)
  lib.calculator = nil
  local done = {}
  for index, change in ipairs(list) do
    local make = changes[change.change]
    if not make then
      error(string.format("change %d is not a kind of change", index), 0)
    end
    local made, result = pcall(make, change)
    if not made then
      error(
        string.format(
          "change %d (%s): %s",
          index,
          change.change,
          tostring(result)
        ),
        0
      )
    end
    done[#done + 1] = result
  end
  build.modFlag = true
  build.buildFlag = true
  runCallback("OnFrame")
  return done
end
