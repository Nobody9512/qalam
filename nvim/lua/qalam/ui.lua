-- Qalam oynasi bilan aloqa. 0 — hamma RPC kanallari: `:restart`dan keyin ham ishlaydi.
local M = {}

function M.send(kind, data)
  vim.rpcnotify(0, "qalam", kind, data or vim.empty_dict())
end

--- Qalam ushlab turgan klavishlarni qo'yib yuborsin.
function M.ready()
  M.send("action", { name = "ready" })
end

--- Klavish bilan chaqirilgan amal: tugagach keyingi klavishlarga yo'l beriladi.
function M.run(name, args)
  local module, fn = name:match("^(.-)%.(.*)$")
  local ok, err = pcall(function()
    require("qalam." .. module)[fn](unpack(args))
  end)
  M.ready()
  if not ok then
    error(err, 0)
  end
end

function M.warn(message)
  vim.notify(message, vim.log.levels.WARN)
end

local waiting = {}

--- Ro'yxatni Qalam'ning tanlash oynasida ochadi.
--- items: { { text, detail?, path?, line?, col? }, ... }
function M.pick(title, items, choose)
  waiting = { items = items, choose = choose }
  M.send("pick", { title = title, items = items })
end

--- Qalam chaqiradi: `index` 1 dan boshlanadi, 0 — bekor qilindi.
function M.picked(index)
  local w = waiting
  waiting = {}
  if w.choose then
    w.choose(index > 0 and w.items[index] or nil, index > 0 and index or nil)
  end
end

function M.open(path, line, col)
  -- Joriy joy jumplist'ga tushadi: Ctrl+O qaytaradi.
  vim.cmd("normal! m'")
  local current = vim.fs.normalize(vim.api.nvim_buf_get_name(0))
  if current ~= vim.fs.normalize(vim.fn.fnamemodify(path, ":p")) then
    vim.cmd.edit(vim.fn.fnameescape(vim.fn.fnamemodify(path, ":.")))
  end
  if line and line > 0 then
    line = math.min(line, vim.api.nvim_buf_line_count(0))
    pcall(vim.api.nvim_win_set_cursor, 0, { line, math.max((col or 1) - 1, 0) })
    vim.cmd("normal! zz")
  end
end

function M.pick_locations(title, items)
  M.pick(title, items, function(item)
    if item then
      M.open(item.path, item.line, item.col)
    end
  end)
end

vim.ui.select = function(items, opts, choose)
  local format = opts.format_item or tostring
  local list = {}
  for i, item in ipairs(items) do
    list[i] = { text = (format(item):gsub("\n", " ")) }
  end
  local title = opts.kind == "codeaction" and "Tuzatish takliflari" or opts.prompt or "Tanlash"
  M.pick(title:gsub(":%s*$", ""), list, function(_, index)
    choose(index and items[index], index)
  end)
end

return M
