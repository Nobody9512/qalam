-- Tablar va holat qatori uchun ma'lumot. Bir necha o'zgarish bitta xabarga yig'iladi.
local ui = require("qalam.ui")
local on = require("qalam.options").on
local M = {}
local queued = false

--- Bitta oynada bo'sh, nomsiz bufer: Qalam boshlash sahifasini chizadi.
local function is_start(buffers)
  return #buffers == 0
    and vim.bo.buftype == ""
    and #vim.api.nvim_tabpage_list_wins(0) == 1
    and vim.api.nvim_buf_line_count(0) == 1
    and vim.api.nvim_buf_get_lines(0, 0, 1, false)[1] == ""
end

--- Boshlash sahifasi uchun 5 ta: avval shu loyihadagilar, joy qolsa boshqalari.
local function recent()
  local root = vim.uv.cwd() .. "/"
  local inside, outside = {}, {}
  for _, path in ipairs(require("qalam.actions").recent_files()) do
    if not path:find("/.git/", 1, true) then
      local list = vim.startswith(path, root) and inside or outside
      list[#list + 1] = path
    end
  end
  return vim.list_slice(vim.list_extend(inside, outside), 1, 5)
end

local function collect()
  local buffers = {}
  for _, buf in ipairs(vim.api.nvim_list_bufs()) do
    if vim.bo[buf].buflisted then
      local path = vim.api.nvim_buf_get_name(buf)
      -- Bo'sh boshlang'ich bufer tab bo'lib ko'rinmaydi.
      if path ~= "" or vim.bo[buf].modified then
        buffers[#buffers + 1] = { id = buf, path = path, modified = vim.bo[buf].modified }
      end
    end
  end
  local start = is_start(buffers)
  local count = vim.diagnostic.count(0)
  local servers = {}
  for _, client in ipairs(vim.lsp.get_clients({ bufnr = 0 })) do
    servers[#servers + 1] = client.name
  end
  return {
    buffers = buffers,
    current = vim.api.nvim_get_current_buf(),
    cwd = vim.uv.cwd(),
    branch = require("qalam.git").branch,
    filetype = vim.bo.filetype,
    errors = count[vim.diagnostic.severity.ERROR] or 0,
    warnings = count[vim.diagnostic.severity.WARN] or 0,
    servers = table.concat(servers, " "),
    start = start,
    recent = start and recent() or {},
  }
end

function M.push()
  if queued then
    return
  end
  queued = true
  vim.schedule(function()
    queued = false
    ui.send("state", collect())
  end)
end

on({
  "VimEnter", "BufEnter", "BufAdd", "BufDelete", "BufFilePost", "FileType",
  "DiagnosticChanged", "LspAttach", "LspDetach", "DirChanged",
  "WinNew", "WinClosed",
}, M.push)
on("OptionSet", M.push, "modified")
on("BufWritePost", function()
  ui.send("files")
end)

return M
