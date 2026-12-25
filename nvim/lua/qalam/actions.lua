-- Qalam menyusi va klavishlar chaqiradigan amallar.
local ui = require("qalam.ui")
local M = {}

local function relative(path)
  return vim.fn.fnamemodify(path, ":.")
end

local function warn(text)
  vim.api.nvim_echo({ { text, "WarningMsg" } }, false, {})
end

function M.buffer_go(id)
  if vim.api.nvim_buf_is_valid(id) then
    vim.api.nvim_set_current_buf(id)
  end
end

--- Oxirgi ishlatilgan boshqa faylga o'tadi: ikki marta chaqirilsa joyiga qaytadi.
function M.buffer_other()
  local current, alternate = vim.api.nvim_get_current_buf(), vim.fn.bufnr("#")
  local best
  for _, info in ipairs(vim.fn.getbufinfo({ buflisted = 1 })) do
    if info.bufnr ~= current and info.name ~= "" then
      if info.bufnr == alternate then
        best = info
        break
      elseif not best or info.lastused > best.lastused then
        best = info
      end
    end
  end
  if best then
    vim.api.nvim_set_current_buf(best.bufnr)
  end
end

--- Oynalarni buzmasdan yopadi; saqlanmagan bo'lsa so'raydi (`force` bo'lmasa).
function M.buffer_close(id, force)
  local buf = (id and id ~= 0) and id or vim.api.nvim_get_current_buf()
  if vim.bo[buf].modified and not force then
    local name = vim.fs.basename(vim.api.nvim_buf_get_name(buf))
    name = name ~= "" and name or "Nomsiz fayl"
    local answer = vim.fn.confirm(("%s saqlansinmi?"):format(name), "&Ha\n&Yo'q\n&Bekor", 1)
    if answer == 1 then
      vim.api.nvim_buf_call(buf, vim.cmd.write)
    elseif answer ~= 2 then
      return
    end
  end
  for _, win in ipairs(vim.fn.win_findbuf(buf)) do
    vim.api.nvim_win_call(win, function()
      local others = vim.tbl_filter(function(b)
        return b ~= buf and vim.bo[b].buflisted
      end, vim.api.nvim_list_bufs())
      local alternate = vim.fn.bufnr("#")
      if vim.tbl_contains(others, alternate) then
        vim.api.nvim_win_set_buf(win, alternate)
      elseif #others > 0 then
        vim.api.nvim_win_set_buf(win, others[#others])
      else
        vim.cmd.enew()
      end
    end)
  end
  if vim.api.nvim_buf_is_valid(buf) then
    vim.api.nvim_buf_delete(buf, { force = true })
  end
end

--- Buyruq qatoridagi yopish buyruqlari: qaysi biri avval saqlaydi.
M.closes = {
  q = false, qu = false, qui = false, quit = false,
  wq = "write", x = "update", xi = "update", xit = "update", exi = "update", exit = "update",
}

--- `:q`, `:wq`, `:x`: bo'lingan oynada shu oynani, aks holda faqat shu faylni yopadi.
function M.close(cmd, bang)
  local windows = vim.tbl_filter(function(win)
    return vim.api.nvim_win_get_config(win).relative == ""
  end, vim.api.nvim_tabpage_list_wins(0))
  local float = vim.api.nvim_win_get_config(0).relative ~= ""
  local ok, err = pcall(function()
    if float or #windows > 1 then
      return vim.cmd(cmd .. (bang and "!" or ""))
    end
    if M.closes[cmd] then
      vim.cmd(M.closes[cmd] .. (bang and "!" or ""))
    end
    M.buffer_close(nil, bang)
  end)
  if not ok then
    vim.api.nvim_echo({ { (tostring(err):gsub("^.-(E%d+:)", "%1")) } }, true, { err = true })
  end
end

function M.buffer_only()
  local current = vim.api.nvim_get_current_buf()
  for _, buf in ipairs(vim.api.nvim_list_bufs()) do
    if buf ~= current and vim.bo[buf].buflisted and not vim.bo[buf].modified then
      vim.api.nvim_buf_delete(buf, {})
    end
  end
end

function M.buffers()
  local items = {}
  for _, info in ipairs(vim.fn.getbufinfo({ buflisted = 1 })) do
    if info.name ~= "" then
      items[#items + 1] = { text = relative(info.name), path = info.name, line = info.lnum }
    end
  end
  ui.pick_locations("Ochiq fayllar", items)
end

-- Shu sessiyada ochilgan fayllar, yangisi oxirida. Yopilgan tabning buferi o'chib ketadi,
-- `v:oldfiles` esa faqat ishga tushganda o'qiladi.
local visited = {}
require("qalam.options").on("BufEnter", function(ev)
  local path = vim.api.nvim_buf_get_name(ev.buf)
  if path ~= "" and vim.bo[ev.buf].buftype == "" then
    visited = vim.tbl_filter(function(p)
      return p ~= path
    end, visited)
    visited[#visited + 1] = path
  end
end)

--- Mavjud fayllar, yangisi birinchi: shu sessiyadagilar, keyin avvalgilari.
function M.recent_files()
  -- Ochiq turgan faylning o'zi kerak emas.
  local seen, paths = { [vim.api.nvim_buf_get_name(0)] = true }, {}
  local all = vim.iter(visited):rev():totable()
  for _, path in ipairs(vim.list_extend(all, vim.v.oldfiles)) do
    if not seen[path] then
      seen[path] = true
      local stat = vim.uv.fs_stat(path)
      if stat and stat.type == "file" then
        paths[#paths + 1] = path
      end
    end
  end
  return paths
end

function M.recent()
  local items = {}
  for _, path in ipairs(M.recent_files()) do
    items[#items + 1] = { text = vim.fn.fnamemodify(path, ":~:."), path = path }
  end
  ui.pick_locations("Oxirgi fayllar", items)
end

local function diagnostics(title, buf)
  local items = {}
  local names = { "xato", "ogohlantirish", "ma'lumot", "maslahat" }
  local list = vim.diagnostic.get(buf)
  table.sort(list, function(a, b)
    if a.severity ~= b.severity then
      return a.severity < b.severity
    end
    return a.bufnr == b.bufnr and a.lnum < b.lnum or a.bufnr < b.bufnr
  end)
  for _, d in ipairs(list) do
    local path = vim.api.nvim_buf_get_name(d.bufnr)
    items[#items + 1] = {
      text = (d.message:gsub("%s*\n%s*", " ")),
      detail = ("%s  %s:%d"):format(names[d.severity], relative(path), d.lnum + 1),
      path = path,
      line = d.lnum + 1,
      col = d.col + 1,
    }
  end
  if #items == 0 then
    return warn("Xato topilmadi")
  end
  ui.pick_locations(title, items)
end

function M.diagnostics()
  diagnostics("Xatolar")
end

function M.diagnostics_buffer()
  diagnostics("Fayldagi xatolar", 0)
end

--- LSP ro'yxati: bitta natija bo'lsa darhol o'tadi.
local function locations(title)
  return {
    on_list = function(what)
      local items = {}
      for _, it in ipairs(what.items) do
        items[#items + 1] = {
          text = vim.trim(it.text),
          detail = ("%s:%d"):format(relative(it.filename), it.lnum),
          path = it.filename,
          line = it.lnum,
          col = it.col,
        }
      end
      if #items == 1 then
        ui.open(items[1].path, items[1].line, items[1].col)
      elseif #items > 1 then
        ui.pick_locations(title, items)
      end
    end,
  }
end

function M.definition()
  vim.lsp.buf.definition(locations("Ta'riflar"))
end
function M.type_definition()
  vim.lsp.buf.type_definition(locations("Tur ta'riflari"))
end
function M.implementation()
  vim.lsp.buf.implementation(locations("Amalga oshirilishi"))
end
function M.references()
  vim.lsp.buf.references(nil, locations("Ishlatilgan joylar"))
end
function M.symbols()
  vim.lsp.buf.document_symbol({
    on_list = function(what)
      local items = {}
      for _, it in ipairs(what.items) do
        local kind, name = it.text:match("^%[(.-)%]%s*(.*)$")
        items[#items + 1] = {
          text = name or it.text,
          detail = kind and kind:lower() or "",
          path = it.filename,
          line = it.lnum,
          col = it.col,
        }
      end
      ui.pick_locations("Belgilar", items)
    end,
  })
end

function M.rename()
  vim.ui.input({ prompt = "Yangi nom: ", default = vim.fn.expand("<cword>") }, function(name)
    if name and name ~= "" then
      vim.lsp.buf.rename(name)
    end
  end)
end
function M.code_action()
  vim.lsp.buf.code_action()
end
function M.hover()
  vim.lsp.buf.hover({ max_width = 90, max_height = 24 })
end
function M.line_diagnostic()
  vim.diagnostic.open_float()
end

function M.format()
  local clients = vim.lsp.get_clients({ bufnr = 0, method = "textDocument/formatting" })
  if #clients == 0 then
    return warn("Bu fayl uchun formatlovchi yo'q")
  end
  vim.lsp.buf.format({ async = true })
end

function M.toggle_hints()
  vim.lsp.inlay_hint.enable(not vim.lsp.inlay_hint.is_enabled())
end
function M.toggle_wrap()
  vim.wo.wrap = not vim.wo.wrap
end
function M.toggle_numbers()
  vim.wo.relativenumber = not vim.wo.relativenumber
end

function M.save()
  vim.cmd(vim.api.nvim_buf_get_name(0) == "" and "echo 'Fayl nomi yo‘q: :w nom'" or "update")
end
function M.split_right()
  vim.cmd.vsplit()
end
function M.split_below()
  vim.cmd.split()
end
--- Yonidagi oynaga; chetga yetilsa fokus Qalam panellariga o'tadi.
local function window(key)
  local before = vim.api.nvim_get_current_win()
  vim.cmd.wincmd(key)
  if vim.api.nvim_get_current_win() == before then
    ui.send("action", { name = "edge_" .. key })
  end
end
function M.window_left()
  window("h")
end
function M.window_down()
  window("j")
end
function M.window_up()
  window("k")
end
function M.window_right()
  window("l")
end
function M.window_next()
  vim.cmd.wincmd("w")
end
function M.window_close()
  if #vim.api.nvim_tabpage_list_wins(0) > 1 then
    vim.cmd.close()
  end
end
function M.quit()
  vim.cmd("confirm qall")
end

--- Yangi fayl yoki (oxiri `/` bo'lsa) papka.
--- Yangi fayl joriy fayl papkasidan boshlab so'raladi; oxiri `/` bo'lsa papka.
function M.new()
  local dir = vim.bo.buftype == "" and vim.fn.expand("%:.:h") or ""
  dir = (dir == "" or dir == ".") and "" or dir .. "/"
  vim.ui.input({ prompt = "Yangi fayl: ", default = dir, completion = "file" }, function(path)
    if path and path ~= "" and path ~= dir then
      M.create(vim.fn.fnamemodify(path, ":p"))
    end
  end)
end

function M.create(path)
  if vim.uv.fs_stat(path) then
    return warn("Bunday nom bor: " .. relative(path))
  end
  local dir = path:match("/$") and path or vim.fs.dirname(path)
  if vim.fn.mkdir(dir, "p") == 0 then
    return warn("Papka yaratilmadi: " .. relative(dir))
  end
  if not path:match("/$") then
    local file, err = vim.uv.fs_open(path, "wx", 420)
    if not file then
      return warn("Yaratilmadi: " .. err)
    end
    vim.uv.fs_close(file)
    ui.open(path)
  end
  ui.send("files")
end

--- Fayl paneli savatga tashlagan fayl yoki papkaning tablari yopiladi.
function M.deleted(path)
  for _, buf in ipairs(vim.api.nvim_list_bufs()) do
    local name = vim.api.nvim_buf_get_name(buf)
    if vim.bo[buf].buflisted and (name == path or vim.startswith(name, path .. "/")) then
      if vim.bo[buf].modified then
        warn(relative(name) .. ": saqlanmagan matni bor, tab ochiq qoldi")
      else
        M.buffer_close(buf)
      end
    end
  end
  ui.send("files")
end

function M.move(from, to)
  if vim.uv.fs_stat(to) then
    return warn("Bunday nom bor: " .. relative(to))
  end
  vim.fn.mkdir(vim.fs.dirname(to), "p")
  local ok, err = vim.uv.fs_rename(from, to)
  if not ok then
    return warn("Nomi o'zgarmadi: " .. err)
  end
  -- Ochiq buferlar yangi nomga ko'chadi, saqlanmagan matn yo'qolmaydi.
  for _, buf in ipairs(vim.api.nvim_list_bufs()) do
    local name = vim.api.nvim_buf_get_name(buf)
    if name == from or vim.startswith(name, from .. "/") then
      vim.api.nvim_buf_set_name(buf, to .. name:sub(#from + 1))
      if not vim.bo[buf].modified and vim.api.nvim_buf_is_loaded(buf) then
        vim.api.nvim_buf_call(buf, function()
          vim.cmd("silent! edit")
        end)
      end
    end
  end
  ui.send("files")
end

return M
