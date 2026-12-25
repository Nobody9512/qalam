-- Copilot: kursor joyidagi taklif va keyingi tahrir. Ikkalasini ham `Tab` qabul qiladi.
-- nvim'ning `inline_completion` moduli olinmadi: u har safar 200 ms kutadi, mos kelmay
-- qolgan taklifni ham ko'rsatib turadi va keyingi tahrirni bilmaydi (`qarorlar.md` #23).
local on = require("qalam.options").on
local diff = require("qalam.diff")
local api = vim.api
local M = {}

local DELAY = 50
local ns = api.nvim_create_namespace("qalam.ai")
local timer = assert(vim.uv.new_timer())
local idle = assert(vim.uv.new_timer())
-- Shuncha vaqt so'rov bo'lmasa server to'xtaydi va 200 MB dan ortiq xotira bo'shaydi.
M.idle = 10 * 60 * 1000
local enabled, started = true, false
local command -- server dasturi; `false` — topilmadi
local pending -- { client, id }: javobi kutilayotgan so'rov
local ghost -- kursor joyidagi taklif
local edit -- keyingi tahrir

local function executable()
  local found = vim.fn.exepath("copilot-language-server")
  if found ~= "" then
    return found
  end
  local copies = vim.fn.glob("~/.local/share/nvim/copilot.lua/lsp/*/*/*/copilot-language-server", true, true)
  return copies[#copies]
end

-- Maxfiy fayllar serverga umuman ochilmaydi.
local secret_names = {
  "^%.env", "%.env$", "%.pem$", "%.key$", "%.p12$", "%.pfx$", "%.kdbx$", "^id_%l", "^%.netrc$",
  "^%.npmrc$", "^%.pgpass$", "secret", "credential",
}
local secret_dirs = { "/%.ssh/", "/%.aws/", "/%.gnupg/", "/%.kube/" }
function M.allowed(buf)
  local path = api.nvim_buf_get_name(buf)
  if path == "" or vim.bo[buf].buftype ~= "" or vim.fn.getfsize(path) > 1024 * 1024 then
    return false
  end
  local name = vim.fs.basename(path):lower()
  for _, pattern in ipairs(secret_names) do
    if name:find(pattern) then
      return false
    end
  end
  for _, pattern in ipairs(secret_dirs) do
    if path:find(pattern) then
      return false
    end
  end
  return true
end

local warned
local function warn(message)
  if message and message ~= "" and message ~= warned then
    warned = message
    vim.notify("Copilot: " .. message, vim.log.levels.WARN)
  end
end

local function start()
  if started or not enabled then
    return
  end
  if command == nil then
    command = executable() or false
  end
  if not command then
    return
  end
  started = true
  vim.lsp.config("copilot", {
    cmd = { command, "--stdio" },
    root_dir = function(buf, on_dir)
      if M.allowed(buf) then
        on_dir(vim.fs.root(buf, ".git") or vim.fs.dirname(api.nvim_buf_get_name(buf)))
      end
    end,
    init_options = {
      editorInfo = { name = "Neovim", version = tostring(vim.version()) },
      editorPluginInfo = { name = "Qalam", version = "0.1.0" },
    },
    settings = { telemetry = { telemetryLevel = "off" } },
    handlers = {
      didChangeStatus = function(_, status)
        if status.kind == "Error" or status.kind == "Warning" then
          warn(status.message)
        end
      end,
    },
    on_init = function(client)
      client:request("checkStatus", vim.empty_dict(), function(_, result)
        if result and result.status ~= "OK" and result.status ~= "MaybeOk" then
          warn("hisobga kirilmagan")
        end
      end)
    end,
  })
  vim.lsp.enable("copilot")
end

local function stop()
  idle:stop()
  vim.lsp.enable("copilot", false)
  started = false
end

local function client_of(buf)
  return enabled and vim.lsp.get_clients({ bufnr = buf, name = "copilot" })[1] or nil
end

local function clear()
  api.nvim_buf_clear_namespace(0, ns, 0, -1)
end

local function cancel()
  timer:stop()
  if pending then
    pending.client:cancel_request(pending.id)
    pending = nil
  end
end

--- Oldingi so'rov bekor bo'ladi; javob kelguncha matn o'zgargan bo'lsa, u tashlanadi.
local function request(client, method, params, done)
  cancel()
  idle:start(M.idle, 0, vim.schedule_wrap(stop))
  local buf, tick = api.nvim_get_current_buf(), api.nvim_buf_get_changedtick(0)
  params.textDocument = { uri = vim.uri_from_bufnr(buf), version = vim.lsp.util.buf_versions[buf] }
  params.position = vim.lsp.util.make_position_params(0, client.offset_encoding).position
  params.context = { triggerKind = 2 }
  local mine = { client = client }
  local ok, id = client:request(method, params, function(err, result)
    if pending == mine then
      pending = nil
    end
    if err or not result or buf ~= api.nvim_get_current_buf() or tick ~= api.nvim_buf_get_changedtick(buf) then
      return
    end
    done(result)
  end, buf)
  if ok then
    mine.id = id
    pending = mine
  end
end

local function line_at(row)
  return api.nvim_buf_get_lines(0, row, row + 1, false)[1] or ""
end
local function byte(client, pos)
  return vim.str_byteindex(line_at(pos.line), client.offset_encoding, pos.character, false)
end
local function accepted(client, item)
  if item.command then
    client:request("workspace/executeCommand", {
      command = item.command.command,
      arguments = item.command.arguments,
    }, function() end)
  end
end

-- Kursor joyidagi taklif ---------------------------------------------------------------

--- Taklifning hali yozilmagan qismi va kursordan keyin almashtiriladigan matn.
local function remaining()
  local cursor = api.nvim_win_get_cursor(0)
  local row, col = cursor[1] - 1, cursor[2]
  if not ghost or ghost.buf ~= api.nvim_get_current_buf() then
    return
  end
  if row < ghost.row or (row == ghost.row and col < ghost.col) or #line_at(ghost.row) < ghost.col then
    return
  end
  local typed = table.concat(api.nvim_buf_get_text(0, ghost.row, ghost.col, row, col, {}), "\n")
  local after = line_at(row):sub(col + 1)
  if not vim.startswith(ghost.text, typed) or not vim.endswith(after, ghost.tail) then
    return
  end
  local rest, replaced = ghost.text:sub(#typed + 1), after:sub(1, #after - #ghost.tail)
  -- Juft qavs kabi o'zi qo'yilgan belgilar taklifning ichida bo'lishi kerak.
  local at = rest:match("^[^\n]*"):find(replaced, 1, true)
  if not at or not rest:find("%S") or rest == replaced then
    return
  end
  return rest, replaced, at, row, col
end

-- Tur maslahatlari taklif bilan aralashmasin: yozilayotgan qatorda ular ko'rinmaydi.
local hints_hidden = false
local on_hint = vim.lsp.handlers["textDocument/inlayHint"]
vim.lsp.handlers["textDocument/inlayHint"] = function(err, result, ctx, config)
  if result and started and api.nvim_get_mode().mode:sub(1, 1) == "i" and ctx.bufnr == api.nvim_get_current_buf() then
    local row = api.nvim_win_get_cursor(0)[1] - 1
    local count = #result
    result = vim.tbl_filter(function(hint)
      return hint.position.line ~= row
    end, result)
    hints_hidden = hints_hidden or #result < count
  end
  return on_hint(err, result, ctx, config)
end
local function hide_hints(row)
  for name, id in pairs(api.nvim_get_namespaces()) do
    if name:find("inlay_hint", 1, true) and #api.nvim_buf_get_extmarks(0, id, { row, 0 }, { row, -1 }, {}) > 0 then
      hints_hidden = true
      api.nvim_buf_clear_namespace(0, id, row, row + 1)
    end
  end
end
local function restore_hints()
  if hints_hidden and vim.lsp.inlay_hint.is_enabled({ bufnr = 0 }) then
    vim.lsp.inlay_hint.enable(false, { bufnr = 0 })
    vim.lsp.inlay_hint.enable(true, { bufnr = 0 })
  end
  hints_hidden = false
end

local function draw_ghost()
  local rest, replaced, at, row, col = remaining()
  -- Tugatish ro'yxati ochiq bo'lsa taklif kutib turadi va u yopilishi bilan chiqadi.
  if not rest or vim.fn.pumvisible() == 1 then
    ghost.shown = false
    return rest ~= nil
  end
  local lines = vim.split(diff.tabs(rest), "\n", { plain = true })
  local first = rest:match("^[^\n]*")
  hide_hints(row)
  local before = replaced == "" and first or first:sub(1, at - 1)
  local below = {}
  for i = 2, #lines do
    below[#below + 1] = { { lines[i], "QalamGhost" } }
  end
  api.nvim_buf_set_extmark(0, ns, row, col, {
    virt_text = { { diff.tabs(before), "QalamGhost" } },
    virt_text_pos = "inline",
    virt_lines = #below > 0 and below or nil,
  })
  if replaced ~= "" and #first >= at + #replaced then
    api.nvim_buf_set_extmark(0, ns, row, col + #replaced, {
      virt_text = { { diff.tabs(first:sub(at + #replaced)), "QalamGhost" } },
      virt_text_pos = "inline",
    })
  end
  ghost.shown = true
  if not ghost.reported then
    ghost.reported = true
    ghost.client:notify("textDocument/didShowCompletion", { item = ghost.item })
  end
  return true
end

local request_edit

local function request_ghost()
  local client = client_of(0)
  local col = api.nvim_win_get_cursor(0)[2]
  -- So'z o'rtasida taklif kerak emas.
  -- Tugatish ro'yxati ochiq bo'lsa rejim `ic`: taklif unda ham oldindan so'raladi.
  if not client or api.nvim_get_mode().mode:sub(1, 1) ~= "i" or api.nvim_get_current_line():sub(col + 1):find("^[%w_]") then
    return
  end
  request(client, "textDocument/inlineCompletion", {
    formattingOptions = { tabSize = vim.fn.shiftwidth(), insertSpaces = vim.bo.expandtab },
  }, function(result)
    local item = (result.items or result)[1]
    if api.nvim_get_mode().mode:sub(1, 1) ~= "i" then
      return
    end
    if not item then
      return request_edit()
    end
    local range = item.range
    local here = vim.lsp.util.make_position_params(0, client.offset_encoding).position
    range = range or { start = here, ["end"] = here }
    if range["end"].line ~= range.start.line then
      return
    end
    ghost = {
      buf = api.nvim_get_current_buf(),
      client = client,
      item = item,
      text = item.insertText,
      row = range.start.line,
      col = byte(client, range.start),
      tail = line_at(range.start.line):sub(byte(client, range["end"]) + 1),
    }
    clear()
    if not draw_ghost() then
      ghost = nil
    end
  end)
end

local function later(callback)
  cancel()
  timer:start(DELAY, 0, vim.schedule_wrap(callback))
end

-- Keyingi tahrir -----------------------------------------------------------------------

local function draw_edit()
  -- Fayl oxiriga qo'shiladigan qator hali yo'q: oxirgi mavjud qator olinadi.
  local line = math.min(edit.hunks[1].row + 1, api.nvim_buf_line_count(0))
  edit.visible = line >= vim.fn.line("w0") and line <= vim.fn.line("w$")
  if not edit.visible then
    api.nvim_buf_set_extmark(0, ns, api.nvim_win_get_cursor(0)[1] - 1, 0, {
      virt_text = { { ("  ⇥ %d "):format(line), "QalamJump" } },
      virt_text_pos = "eol",
    })
  end
  diff.draw(ns, edit.hunks)
end

--- Serverdan kelgan oraliqni butun qatorlarga keltirib, faqat o'zgargan bo'laklarni oladi.
local function hunks_of(client, item)
  local from, to, text = item.range.start, item.range["end"], item.text
  local last = api.nvim_buf_line_count(0) - 1
  if from.line > last then
    return {}
  end
  local to_row, to_col = to.line, byte(client, to)
  if to_row > last then
    to_row, to_col = last, #line_at(last)
    text = text:gsub("\n$", "")
  end
  local old = api.nvim_buf_get_lines(0, from.line, to_row + 1, false)
  text = old[1]:sub(1, byte(client, from)) .. text .. old[#old]:sub(to_col + 1)
  return diff.hunks(old, vim.split(text, "\n", { plain = true }), from.line)
end

function request_edit()
  local client = client_of(0)
  if not client or not vim.bo.modifiable then
    return
  end
  request(client, "textDocument/copilotInlineEdit", {}, function(result)
    local item = (result.edits or {})[1]
    local mode = api.nvim_get_mode().mode
    if not item or (mode ~= "n" and mode:sub(1, 1) ~= "i") then
      return
    end
    local hunks = hunks_of(client, item)
    if #hunks == 0 then
      return
    end
    edit = { client = client, item = item, hunks = hunks, tick = api.nvim_buf_get_changedtick(0) }
    clear()
    draw_edit()
    -- `didShowInlineEdit` ataylab yuborilmaydi: undan keyin server zanjirni uzib qo'yadi.
  end)
end

-- Tashqi amallar -----------------------------------------------------------------------

function M.dismiss()
  cancel()
  clear()
  ghost, edit = nil, nil
end

--- `Tab` hozir nimani qabul qilishi mumkinligi.
function M.ready()
  if ghost and ghost.shown then
    return true
  end
  return edit ~= nil and edit.tick == api.nvim_buf_get_changedtick(0)
end

function M.accept()
  if ghost and ghost.shown then
    local rest, replaced, _, row, col = remaining()
    if not rest then
      return
    end
    local lines = vim.split(rest, "\n", { plain = true })
    accepted(ghost.client, ghost.item)
    M.dismiss()
    api.nvim_buf_set_text(0, row, col, row, col + #replaced, lines)
    api.nvim_win_set_cursor(0, { row + #lines, (#lines == 1 and col or 0) + #lines[#lines] })
    return
  end
  if not edit or edit.tick ~= api.nvim_buf_get_changedtick(0) then
    return
  end
  local current, first = edit, edit.hunks[1]
  if not current.visible then
    vim.cmd("normal! m'")
    api.nvim_win_set_cursor(0, { math.min(first.row + 1, api.nvim_buf_line_count(0)), 0 })
    vim.cmd("normal! zz")
    clear()
    draw_edit()
    -- Joyi aylantirilgandan keyin har doim ko'rinadi: ikkinchi `Tab` qabul qiladi.
    current.visible = true
    return
  end
  accepted(current.client, current.item)
  M.dismiss()
  diff.apply(current.hunks)
end

function M.toggle()
  enabled = not enabled
  M.dismiss()
  if not enabled then
    stop()
  else
    start()
  end
end

-- Hodisalar ----------------------------------------------------------------------------

local seen -- oxirgi ko'rilgan matn: kursor yurishi yangi so'rov bermaydi
on({ "TextChangedI", "TextChangedP", "CursorMovedI", "CompleteDone" }, function()
  start()
  if not started then
    return
  end
  local tick = api.nvim_buf_get_changedtick(0)
  clear()
  edit = nil
  if ghost and draw_ghost() then
    seen = tick
    return
  end
  ghost = nil
  if tick ~= seen then
    seen = tick
    later(request_ghost)
  end
end)

local entered
on("InsertEnter", function()
  start()
  M.dismiss()
  entered = api.nvim_buf_get_changedtick(0)
  seen = entered
  later(function()
    -- Bor kod ustida shunchaki yozish rejimiga kirilganda taklif chiqmaydi.
    if not api.nvim_get_current_line():find("%S") then
      request_ghost()
    end
  end)
end)
on("InsertLeave", function()
  M.dismiss()
  restore_hints()
  if started and entered ~= api.nvim_buf_get_changedtick(0) then
    later(request_edit)
  end
end)
on("TextChanged", function()
  M.dismiss()
  if not started or vim.bo.buftype ~= "" then
    return
  end
  -- Bekor qilingan o'zgarish qayta taklif qilinmaydi.
  local undo = vim.fn.undotree()
  if undo.seq_cur == undo.seq_last then
    later(request_edit)
  end
end)
on("BufLeave", M.dismiss)
on("BufEnter", function(ev)
  local client = started and client_of(ev.buf)
  if client then
    client:notify("textDocument/didFocus", { textDocument = { uri = vim.uri_from_bufnr(ev.buf) } })
  end
end)

return M
