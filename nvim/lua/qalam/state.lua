-- Tablar va holat qatori uchun ma'lumot. Bir necha o'zgarish bitta xabarga yig'iladi.
local ui = require("qalam.ui")
local on = require("qalam.options").on
local M = {}
local queued = false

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
}, M.push)
on("OptionSet", M.push, "modified")
on("BufWritePost", function()
  ui.send("files")
end)

return M
