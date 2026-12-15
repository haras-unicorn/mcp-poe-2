-- Gives Path of Building its files from the engine, and nothing else.
--
-- PoB opens its files with `io.open`, `loadfile`, `dofile` and `require`, by
-- paths relative to its `src` directory. This replaces those four with ones
-- that ask `read`, which the engine passes in, and which returns the contents
-- of a file or nil. Everything is read-only.
local read = ...

local READ_ONLY = "the files of Path of Building are read-only"

-- NOTE: PoB's own modules, in the order `require` looks for them
local MODULE_PATHS = {
  "%s.lua",
  "%s/init.lua",
  "../runtime/lua/%s.lua",
  "../runtime/lua/%s/init.lua",
}

local File = {}
File.__index = File

local function open_content(content)
  return setmetatable({ content = content, position = 1 }, File)
end

function File:read(...)
  local formats = { ... }
  local count = select("#", ...)
  if count == 0 then
    formats = { "*l" }
    count = 1
  end
  local results = {}
  for index = 1, count do
    local value = self:read_one(formats[index])
    results[index] = value
    if value == nil then
      return unpack(results, 1, index)
    end
  end
  return unpack(results, 1, count)
end

function File:read_one(format)
  local content = self.content
  if type(format) == "number" then
    if self.position > #content and format > 0 then
      return nil
    end
    local text = content:sub(self.position, self.position + format - 1)
    self.position = self.position + #text
    return text
  end
  local kind = tostring(format):gsub("^%*", ""):sub(1, 1)
  if kind == "a" then
    local text = content:sub(self.position)
    self.position = #content + 1
    return text
  elseif kind == "l" or kind == "L" then
    if self.position > #content then
      return nil
    end
    local stop = content:find("\n", self.position, true)
    local line
    if stop then
      line = content:sub(self.position, kind == "L" and stop or stop - 1)
      self.position = stop + 1
    else
      line = content:sub(self.position)
      self.position = #content + 1
    end
    return line
  end
  error("bad argument to 'read' (invalid format '" .. tostring(format) .. "')")
end

function File:lines(...)
  local formats = { ... }
  local count = select("#", ...)
  return function()
    return self:read(unpack(formats, 1, count))
  end
end

function File:seek(whence, offset)
  whence = whence or "cur"
  offset = offset or 0
  local base
  if whence == "set" then
    base = 0
  elseif whence == "cur" then
    base = self.position - 1
  elseif whence == "end" then
    base = #self.content
  else
    error(
      "bad argument to 'seek' (invalid option '" .. tostring(whence) .. "')"
    )
  end
  local target = base + offset
  if target < 0 then
    return nil, "Invalid argument", 22
  end
  self.position = target + 1
  return target
end

function File:close()
  return true
end

function File:write()
  return nil, READ_ONLY
end

function File:flush()
  return self
end

function File:setvbuf()
  return true
end

local function open(path, mode)
  if (mode or "r"):find("[wa+]") then
    return nil, path .. ": " .. READ_ONLY, 1
  end
  local content = read(path)
  if content == nil then
    return nil, path .. ": No such file or directory", 2
  end
  return open_content(content)
end

local console_lines = io.lines

local function lines(path, ...)
  if path == nil then
    return console_lines()
  end
  local file, message = open(path, "r")
  if not file then
    error(message, 2)
  end
  return file:lines(...)
end

local function compile(content, path)
  -- NOTE: some of PoB's files start with a byte order mark, which Lua's own
  -- file loading skips and loading from a string does not
  if content:sub(1, 3) == "\239\187\191" then
    content = content:sub(4)
  end
  return loadstring(content, "@" .. path)
end

local function load_file(path)
  local content = read(path)
  if content == nil then
    return nil, path .. ": No such file or directory"
  end
  return compile(content, path)
end

local function run_file(path)
  local chunk, message = load_file(path)
  if not chunk then
    error(message, 2)
  end
  return chunk()
end

local function find_module(name)
  local relative = (name:gsub("%.", "/"))
  local tried = {}
  for _, template in ipairs(MODULE_PATHS) do
    local path = template:format(relative)
    local content = read(path)
    if content ~= nil then
      local chunk, message = compile(content, path)
      if not chunk then
        error(message, 0)
      end
      return chunk
    end
    tried[#tried + 1] = "\n\tno file '" .. path .. "' in the source of PoB"
  end
  return table.concat(tried)
end

io.open = open
io.lines = lines
loadfile = load_file
dofile = run_file

-- NOTE: nothing outside the source of PoB may be loaded, and what PoB does
-- not have it does without, like the C libraries it asks for in `pcall`
local searchers = package.searchers or package.loaders
searchers[2] = find_module
searchers[3] = nil
searchers[4] = nil
package.path = ""
package.cpath = ""
