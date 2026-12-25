-- O'zgargan qatorlar belgisi, ular orasida yurish, qaytarish va diff.
local M = {}
local on = require("qalam.options").on
local ns = vim.api.nvim_create_namespace("qalam.git")

--- buf -> { base = matn, hunks = { { base_start, base_count, start, count } }, timer }
local state = {}
M.branch = ""

local function text_of(buf)
  local lines = vim.api.nvim_buf_get_lines(buf, 0, -1, false)
  return table.concat(lines, "\n") .. "\n"
end

local function refresh_signs(buf)
  local s = state[buf]
  if not s or not s.base or not vim.api.nvim_buf_is_loaded(buf) then
    return
  end
  s.hunks = vim.text.diff(s.base, text_of(buf), { result_type = "indices", algorithm = "histogram" })
  vim.api.nvim_buf_clear_namespace(buf, ns, 0, -1)
  local last = vim.api.nvim_buf_line_count(buf)
  local function sign(line, text, hl)
    vim.api.nvim_buf_set_extmark(buf, ns, math.min(math.max(line, 1), last) - 1, 0, {
      sign_text = text,
      sign_hl_group = hl,
      priority = 5,
    })
  end
  for _, h in ipairs(s.hunks) do
    local _, removed, start, added = unpack(h)
    if added == 0 then
      sign(start, "▁", "GitDelete")
    else
      for line = start, start + added - 1 do
        sign(line, "▎", removed == 0 and "GitAdd" or "GitChange")
      end
    end
  end
end

--- Bufer matni bilan bir xil shaklga keltiradi: `\r`siz va oxirida bitta `\n`.
local function normalize(buf, base)
  if vim.bo[buf].fileformat == "dos" then
    base = base:gsub("\r\n", "\n")
  end
  return base:sub(-1) == "\n" and base or base .. "\n"
end

local function forget(buf)
  local s = state[buf]
  if s and s.timer then
    s.timer:close()
  end
  state[buf] = nil
end

local function load_base(buf)
  local path = vim.api.nvim_buf_get_name(buf)
  if vim.bo[buf].buftype ~= "" or path == "" or not vim.uv.fs_stat(path) then
    return
  end
  local dir, name = vim.fs.dirname(path), vim.fs.basename(path)
  -- Index'dagi nusxa: `git add` qilingan o'zgarish belgi bo'lib turmaydi.
  vim.system({ "git", "show", ":./" .. name }, { cwd = dir }, function(out)
    vim.schedule(function()
      if vim.api.nvim_buf_is_valid(buf) then
        if out.code == 0 then
          state[buf] = state[buf] or {}
          state[buf].base = normalize(buf, out.stdout)
          refresh_signs(buf)
        else
          forget(buf)
          vim.api.nvim_buf_clear_namespace(buf, ns, 0, -1)
        end
      end
    end)
  end)
end

local function load_branch()
  vim.system({ "git", "branch", "--show-current" }, { cwd = vim.uv.cwd() }, function(out)
    vim.schedule(function()
      M.branch = out.code == 0 and vim.trim(out.stdout) or ""
      require("qalam.state").push()
    end)
  end)
end

on({ "BufReadPost", "BufWritePost" }, function(ev)
  load_base(ev.buf)
end)
on({ "VimEnter", "FocusGained", "DirChanged" }, function()
  load_branch()
  load_base(vim.api.nvim_get_current_buf())
end)
on({ "TextChanged", "InsertLeave", "TextChangedI" }, function(ev)
  local s = state[ev.buf]
  if not s then
    return
  end
  s.timer = s.timer or assert(vim.uv.new_timer())
  s.timer:start(150, 0, vim.schedule_wrap(function()
    refresh_signs(ev.buf)
  end))
end)
on("BufWipeout", function(ev)
  forget(ev.buf)
end)

local function hunk_line(h)
  return math.max(h[3], 1)
end

function M.jump(forward)
  local hunks = (state[vim.api.nvim_get_current_buf()] or {}).hunks or {}
  local line = vim.api.nvim_win_get_cursor(0)[1]
  local target
  for _, h in ipairs(hunks) do
    if forward and hunk_line(h) > line then
      target = hunk_line(h)
      break
    elseif not forward and hunk_line(h) < line then
      target = hunk_line(h)
    end
  end
  if target then
    vim.api.nvim_win_set_cursor(0, { target, 0 })
  end
end

--- Kursor ostidagi o'zgarishni index holatiga qaytaradi (`u` bilan bekor qilinadi).
function M.reset_hunk()
  local buf = vim.api.nvim_get_current_buf()
  local s = state[buf]
  local line = vim.api.nvim_win_get_cursor(0)[1]
  for _, h in ipairs(s and s.hunks or {}) do
    local base_start, removed, start, added = unpack(h)
    if line >= hunk_line(h) and line <= math.max(start + added - 1, hunk_line(h)) then
      local old = vim.list_slice(vim.split(s.base, "\n"), base_start, base_start + removed - 1)
      -- Faqat o'chirilgan joyda `start` — o'chirilgan qatordan oldingi qator.
      local from = added == 0 and start or start - 1
      vim.api.nvim_buf_set_lines(buf, from, from + added, false, removed > 0 and old or {})
      return refresh_signs(buf)
    end
  end
end

--- Joriy faylning index bilan farqi yonma-yon; ikkinchi marta bosilsa yopiladi.
function M.diff()
  for _, win in ipairs(vim.api.nvim_tabpage_list_wins(0)) do
    if vim.b[vim.api.nvim_win_get_buf(win)].qalam_diff then
      vim.api.nvim_win_close(win, true)
      vim.cmd("diffoff!")
      return
    end
  end
  local buf = vim.api.nvim_get_current_buf()
  local s = state[buf]
  if not s then
    return vim.api.nvim_echo({ { "Bu fayl git'da yo'q", "WarningMsg" } }, false, {})
  end
  local main = vim.api.nvim_get_current_win()
  local filetype = vim.bo[buf].filetype
  vim.cmd("leftabove vnew")
  local base = vim.api.nvim_get_current_buf()
  vim.bo[base].buftype = "nofile"
  vim.bo[base].bufhidden = "wipe"
  vim.bo[base].buflisted = false
  vim.b[base].qalam_diff = true
  vim.api.nvim_buf_set_lines(base, 0, -1, false, vim.split((s.base:gsub("\n$", "")), "\n"))
  vim.bo[base].modifiable = false
  pcall(vim.treesitter.start, base, vim.treesitter.language.get_lang(filetype))
  vim.cmd.diffthis()
  vim.api.nvim_set_current_win(main)
  vim.cmd.diffthis()
end

--- O'zgargan fayllar ro'yxati.
function M.changed()
  local ui = require("qalam.ui")
  local cwd = vim.uv.cwd()
  vim.system({ "git", "status", "--porcelain", "-z" }, { cwd = cwd }, function(out)
    vim.schedule(function()
      if out.code ~= 0 then
        return vim.api.nvim_echo({ { "Bu papka git'da emas", "WarningMsg" } }, false, {})
      end
      local root = vim.trim(vim.system({ "git", "rev-parse", "--show-toplevel" }, { cwd = cwd }):wait().stdout)
      local items, skip = {}, false
      for entry in out.stdout:gmatch("[^%z]+") do
        if skip then
          skip = false
        else
          local code, path = entry:sub(1, 2), entry:sub(4)
          -- Nomi o'zgargan faylda keyingi yozuv — eski nomi.
          skip = code:find("[RC]") ~= nil
          if not code:find("D") then
            items[#items + 1] =
              { text = path, detail = vim.trim(code), path = root .. "/" .. path }
          end
        end
      end
      ui.pick_locations("O'zgargan fayllar", items)
    end)
  end)
end

vim.keymap.set("n", "]h", function()
  M.jump(true)
end)
vim.keymap.set("n", "[h", function()
  M.jump(false)
end)

return M
