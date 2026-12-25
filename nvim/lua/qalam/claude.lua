-- Claude Code bilan bog'lanish: panel (`Space a a`), belgilanganini yuborish (`Space a s`) va
-- taklif qilingan o'zgarishni faylga yozilishidan oldin ko'rsatish. Protokol rasmiy
-- hujjatlashtirilmagan (`docs/ai.md`): buzilsa ham Claude oddiy terminalda ishlayveradi.
local ui = require("qalam.ui")
local on = require("qalam.options").on
local diff = require("qalam.diff")
local api = vim.api
local M = {}

local ns = api.nvim_create_namespace("qalam.claude")
local port, lock
local clients = {} -- ulangan va tayyor mijozlar
local mentions = {} -- ulanishni kutayotgan havolalar
local reviews = {} -- ochiq takliflar, eskisidan yangisiga
local focused = true

local function warn(message)
  vim.notify(message, vim.log.levels.WARN)
end

local function notify(method, params)
  local text = vim.json.encode({ jsonrpc = "2.0", method = method, params = params })
  for client in pairs(clients) do
    client.send(text)
  end
end

local function content(...)
  local parts = {}
  for _, text in ipairs({ ... }) do
    parts[#parts + 1] = { type = "text", text = text }
  end
  return { content = parts }
end

-- Belgilangan joy ------------------------------------------------------------------------

local function sendable(buf)
  return vim.bo[buf].buftype == "" and api.nvim_buf_get_name(buf) ~= "" and require("qalam.ai").allowed(buf)
end

local function selection()
  local buf = api.nvim_get_current_buf()
  if not sendable(buf) then
    return
  end
  local path = api.nvim_buf_get_name(buf)
  local mode = api.nvim_get_mode().mode
  local cursor = api.nvim_win_get_cursor(0)
  local from = { line = cursor[1] - 1, character = cursor[2] }
  local to, text = from, ""
  if mode:find("^[vV\22]") then
    local a, b = vim.fn.getpos("v"), vim.fn.getpos(".")
    if a[2] > b[2] or (a[2] == b[2] and a[3] > b[3]) then
      a, b = b, a
    end
    local last = vim.fn.getline(b[2])
    if mode == "V" then
      from = { line = a[2] - 1, character = 0 }
      -- Bo'sh qatorda `character = 0` "bu qator kirmaydi" degani bo'lardi.
      to = { line = b[2] - 1, character = math.max(#last, 1) }
    else
      from = { line = a[2] - 1, character = a[3] - 1 }
      local column = math.min(b[3], #last)
      to = { line = b[2] - 1, character = math.max(column > 0 and column + vim.str_utf_end(last, column) or 0, 1) }
    end
    local kind = mode == "V" and "V" or "v"
    text = table.concat(vim.fn.getregion(a, b, { type = kind }), "\n")
  end
  return {
    text = text,
    filePath = path,
    fileUrl = vim.uri_from_fname(path),
    selection = { start = from, ["end"] = to, isEmpty = text == "" },
  }
end

local latest
local timer = assert(vim.uv.new_timer())
on({ "CursorMoved", "CursorMovedI", "ModeChanged", "BufEnter" }, function()
  if next(clients) then
    timer:start(120, 0, vim.schedule_wrap(function()
      local now = selection()
      if now and not vim.deep_equal(now, latest) then
        latest = now
        notify("selection_changed", now)
      end
    end))
  end
end)

local function flush()
  if next(clients) then
    for _, mention in ipairs(mentions) do
      notify("at_mentioned", mention)
    end
    mentions = {}
  end
end

-- Diskdagi o'zgarishlar -------------------------------------------------------------------

-- Claude ulangan paytda ochiq fayllar papkasi kuzatiladi: u yozgan narsa editorda darhol
-- ko'rinadi. Kuzatuv hodisali, bo'sh turganda ish yo'q.
local watchers = {}
local changed = assert(vim.uv.new_timer())
local function watch()
  if not next(clients) then
    return
  end
  for _, info in ipairs(vim.fn.getbufinfo({ buflisted = 1 })) do
    local dir = vim.bo[info.bufnr].buftype == "" and info.name ~= "" and vim.fs.dirname(info.name)
    if dir and not watchers[dir] and vim.uv.fs_stat(dir) then
      local handle = assert(vim.uv.new_fs_event())
      watchers[dir] = handle
      handle:start(dir, {}, function()
        changed:start(100, 0, vim.schedule_wrap(function()
          if vim.fn.getcmdwintype() == "" then
            vim.cmd("silent! checktime")
          end
          ui.send("files")
        end))
      end)
    end
  end
end
local function unwatch()
  for _, handle in pairs(watchers) do
    handle:close()
  end
  watchers = {}
end
on({ "BufAdd", "BufEnter" }, vim.schedule_wrap(watch))

-- Fayl diskda ham, editorda ham o'zgargan: saqlanmagan matn yo'qolmaydi. O'zgarmagan
-- fayllarni nvim o'zi qayta o'qiydi va bu hodisa kelmaydi.
on("FileChangedShell", function(ev)
  if vim.v.fcs_reason == "conflict" then
    vim.v.fcs_choice = ""
    warn(vim.fn.fnamemodify(ev.file, ":.") .. ": diskda ham o'zgardi, saqlanmagan matningiz qoldirildi")
  elseif vim.v.fcs_reason ~= "deleted" then
    vim.v.fcs_choice = "reload"
  end
end)

-- Taklifni ko'rish ------------------------------------------------------------------------

local function lines_of(text)
  text = text:gsub("\r\n", "\n"):gsub("\n$", "")
  return text == "" and {} or vim.split(text, "\n", { plain = true })
end

local function read(path)
  local file = io.open(path, "rb")
  local text = file and file:read("*a") or ""
  if file then
    file:close()
  end
  return text
end

local function show(review)
  if not api.nvim_buf_is_valid(review.buf) then
    return
  end
  if api.nvim_get_mode().mode ~= "n" then
    vim.cmd("stopinsert")
    api.nvim_feedkeys(vim.keycode("<C-\\><C-n>"), "nx", false)
  end
  local current = api.nvim_get_current_buf()
  if current ~= review.buf then
    review.previous = current
    api.nvim_win_set_buf(0, review.buf)
  end
  review.shown = vim.uv.now()
  diff.review(ns, review.hunks)
end

--- `answer`: "FILE_SAVED", "DIFF_REJECTED" yoki `nil` — mijoz endi kutmayapti.
local function resolve(review, answer)
  if review.done then
    return
  end
  review.done = true
  reviews = vim.tbl_filter(function(r)
    return r ~= review
  end, reviews)
  if answer then
    review.reply(content(answer, answer == "FILE_SAVED" and review.text or review.tab))
  end
  -- Bufer o'chirish hodisasi ichidan chaqirilgan bo'lishi mumkin.
  vim.schedule(function()
    if api.nvim_buf_is_valid(review.buf) then
      local back = review.previous
      if back and api.nvim_buf_is_valid(back) and vim.bo[back].buflisted then
        for _, win in ipairs(vim.fn.win_findbuf(review.buf)) do
          api.nvim_win_set_buf(win, back)
        end
        api.nvim_buf_delete(review.buf, { force = true })
      else
        require("qalam.actions").buffer_close(review.buf, true)
      end
    end
    if #reviews > 0 and not focused then
      show(reviews[#reviews])
    end
  end)
end

local function open_diff(client, args, reply)
  local path = args.new_file_path or args.old_file_path
  local text = args.new_file_contents or ""
  local new = lines_of(text)
  local review = {
    client = client,
    tab = args.tab_name,
    text = text,
    reply = reply,
    hunks = diff.hunks(lines_of(read(args.old_file_path or path)), new, 0),
  }
  for _, old in ipairs(reviews) do
    if old.tab == review.tab then
      resolve(old, "DIFF_REJECTED")
    end
  end
  local buf = api.nvim_create_buf(true, true)
  review.buf = buf
  local name = "claude://" .. path
  api.nvim_buf_set_name(buf, vim.fn.bufexists(name) == 1 and ("claude://%d%s"):format(buf, path) or name)
  api.nvim_buf_set_lines(buf, 0, -1, false, new)
  vim.bo[buf].modifiable = false
  vim.bo[buf].modified = false
  local language = vim.treesitter.language.get_lang(vim.filetype.match({ filename = path, buf = buf }) or "")
  pcall(vim.treesitter.start, buf, language)

  local function key(lhs, answer)
    vim.keymap.set("n", lhs, function()
      -- Taklif boshqa ish ustida chiqib qolgan bo'lishi mumkin: ulgurmagan klavish hisoblanmaydi.
      if vim.uv.now() - review.shown > 400 then
        resolve(review, answer)
      end
    end, { buffer = buf, nowait = true, silent = true })
  end
  key("<CR>", "FILE_SAVED")
  key("<Esc>", "DIFF_REJECTED")
  for lhs, step in pairs({ ["]h"] = 1, ["[h"] = -1 }) do
    vim.keymap.set("n", lhs, function()
      diff.jump(review.hunks, step)
    end, { buffer = buf, silent = true })
  end
  -- `×`, `:q` va hokazo bilan yopilsa ham bu rad javobi.
  api.nvim_create_autocmd({ "BufDelete", "BufWipeout" }, {
    buffer = buf,
    callback = function()
      resolve(review, "DIFF_REJECTED")
    end,
  })
  api.nvim_create_autocmd("BufWinEnter", {
    buffer = buf,
    callback = function()
      review.shown = vim.uv.now()
      vim.schedule(function()
        if not review.done and api.nvim_get_current_buf() == buf then
          diff.review(ns, review.hunks)
        end
      end)
    end,
  })
  review.shown = vim.uv.now()
  reviews[#reviews + 1] = review
  -- Editorda yozib turganda matn almashib qolmaydi: taklif tab bo'lib kutadi.
  if focused and api.nvim_get_mode().mode ~= "n" then
    warn("Claude taklifi: " .. vim.fn.fnamemodify(path, ":."))
  else
    show(review)
  end
end

-- Claude chaqiradigan amallar -------------------------------------------------------------

local severity = { "Error", "Warning", "Info", "Hint" }
local function path_of(uri)
  return vim.startswith(uri, "file://") and vim.uri_to_fname(uri) or uri
end
local function loaded(path)
  for _, info in ipairs(vim.fn.getbufinfo({ bufloaded = 1 })) do
    if info.name == path then
      return info.bufnr
    end
  end
end

local tools = {}
function tools.getDiagnostics(args)
  local wanted = args.uri and path_of(args.uri)
  local buffers = {}
  for _, info in ipairs(vim.fn.getbufinfo({ buflisted = 1 })) do
    if (not wanted or info.name == wanted) and sendable(info.bufnr) then
      buffers[#buffers + 1] = info
    end
  end
  local files = {}
  for _, info in ipairs(buffers) do
    local list = {}
    for _, d in ipairs(vim.diagnostic.get(info.bufnr)) do
      list[#list + 1] = {
        message = d.message,
        severity = severity[d.severity] or "Info",
        range = {
          start = { line = d.lnum, character = d.col },
          ["end"] = { line = d.end_lnum or d.lnum, character = d.end_col or d.col },
        },
        source = d.source,
        code = d.code and tostring(d.code) or nil,
      }
    end
    if #list > 0 or wanted then
      files[#files + 1] = { uri = vim.uri_from_fname(info.name), diagnostics = list }
    end
  end
  return content(vim.json.encode(files))
end
function tools.getCurrentSelection()
  local now = selection() or latest
  return content(vim.json.encode(now and vim.tbl_extend("error", { success = true }, now)
    or { success = false, message = "No active editor found" }))
end
tools.getLatestSelection = tools.getCurrentSelection
function tools.getOpenEditors()
  local tabs = {}
  for _, info in ipairs(vim.fn.getbufinfo({ buflisted = 1 })) do
    if sendable(info.bufnr) then
      tabs[#tabs + 1] = {
        uri = vim.uri_from_fname(info.name),
        isActive = info.bufnr == api.nvim_get_current_buf(),
        label = vim.fs.basename(info.name),
        languageId = vim.bo[info.bufnr].filetype,
        isDirty = vim.bo[info.bufnr].modified,
      }
    end
  end
  return content(vim.json.encode({ tabs = tabs }))
end
function tools.getWorkspaceFolders()
  local cwd = vim.uv.cwd()
  local folder = { name = vim.fs.basename(cwd), uri = vim.uri_from_fname(cwd), path = cwd }
  return content(vim.json.encode({ success = true, folders = { folder }, rootPath = cwd }))
end
function tools.openFile(args)
  local line = 1
  if args.startText and args.startText ~= "" then
    for i, text in ipairs(lines_of(read(args.filePath))) do
      if text:find(vim.split(args.startText, "\n")[1], 1, true) then
        line = i
        break
      end
    end
  end
  if vim.uv.fs_stat(args.filePath) and api.nvim_get_mode().mode == "n" then
    ui.open(args.filePath, line)
    return content("Opened file: " .. args.filePath)
  end
  error("could not open " .. args.filePath, 0)
end
function tools.checkDocumentDirty(args)
  local buf = loaded(args.filePath)
  return content(vim.json.encode(buf and { success = true, filePath = args.filePath, isDirty = vim.bo[buf].modified, isUntitled = false }
    or { success = false, message = "Document not open: " .. args.filePath }))
end
function tools.saveDocument(args)
  local buf = loaded(args.filePath)
  if buf then
    api.nvim_buf_call(buf, function()
      vim.cmd("silent update")
    end)
  end
  return content(vim.json.encode(buf and { success = true, filePath = args.filePath, saved = true }
    or { success = false, message = "Document not open: " .. args.filePath }))
end
function tools.close_tab(args)
  for _, review in ipairs(reviews) do
    if review.tab == args.tab_name then
      resolve(review, "DIFF_REJECTED")
    end
  end
  return content("TAB_CLOSED")
end
function tools.closeAllDiffTabs()
  local count = #reviews
  for _, review in ipairs(reviews) do
    resolve(review, "DIFF_REJECTED")
  end
  return content(("CLOSED_%d_DIFF_TABS"):format(count))
end

local text, flag = { type = "string" }, { type = "boolean" }
local listed = {
  { "openFile", "Open a file in the editor", { filePath = text, startText = text, endText = text, preview = flag, makeFrontmost = flag }, { "filePath" } },
  { "openDiff", "Show a proposed change and wait for the user's decision",
    { old_file_path = text, new_file_path = text, new_file_contents = text, tab_name = text },
    { "old_file_path", "new_file_path", "new_file_contents", "tab_name" } },
  { "getDiagnostics", "Get language diagnostics from the editor", { uri = text } },
  { "getCurrentSelection", "Get the current selection in the editor" },
  { "getLatestSelection", "Get the most recent selection" },
  { "getOpenEditors", "Get the open files" },
  { "getWorkspaceFolders", "Get the workspace folders" },
  { "checkDocumentDirty", "Check whether a document has unsaved changes", { filePath = text }, { "filePath" } },
  { "saveDocument", "Save a document", { filePath = text }, { "filePath" } },
  { "closeAllDiffTabs", "Close all diff tabs" },
}

local methods = {}
function methods.initialize(_, params)
  return {
    protocolVersion = params.protocolVersion or "2025-03-26",
    capabilities = { tools = { listChanged = false }, prompts = { listChanged = false } },
    serverInfo = { name = "qalam", version = "0.1.0" },
  }
end
function methods.ping()
  return vim.empty_dict()
end
methods["prompts/list"] = function()
  return { prompts = {} }
end
methods["resources/list"] = function()
  return { resources = {} }
end
methods["tools/list"] = function()
  return {
    tools = vim.tbl_map(function(t)
      return {
        name = t[1],
        description = t[2],
        inputSchema = { type = "object", properties = t[3] or vim.empty_dict(), required = t[4] or {} },
      }
    end, listed),
  }
end

local function received(client, message)
  local ok, request = pcall(vim.json.decode, message, { luanil = { object = true } })
  if not ok or type(request) ~= "table" or not request.method then
    return
  end
  local params = request.params or {}
  if not request.id then
    if request.method == "notifications/initialized" then
      clients[client] = true
      latest = nil
      watch()
      -- Claude'ning kiritish maydoni ulanishdan sal keyin tayyor bo'ladi.
      vim.defer_fn(flush, 600)
    end
    return
  end
  local function reply(result, failure)
    client.send(vim.json.encode({ jsonrpc = "2.0", id = request.id, result = result, error = failure }))
  end
  local args = params.arguments or {}
  if request.method == "tools/call" and params.name == "openDiff" then
    local shown, err = pcall(open_diff, client, args, reply)
    if not shown then
      reply(nil, { code = -32000, message = tostring(err) })
    end
    return
  end
  local method = methods[request.method]
  if request.method == "tools/call" and tools[params.name] then
    method = function()
      return tools[params.name](args)
    end
  end
  if not method then
    return reply(nil, { code = -32601, message = "Method not found" })
  end
  local done, result = pcall(method, client, params)
  if done then
    reply(result)
  else
    reply(nil, { code = -32000, message = tostring(result) })
  end
end

local function disconnected(client)
  clients[client] = nil
  for _, review in ipairs(reviews) do
    if review.client == client then
      resolve(review)
    end
  end
  if not next(clients) then
    unwatch()
  end
end

-- Panel -----------------------------------------------------------------------------------

local function listen()
  if port then
    return
  end
  local token = vim.uv.random(16):gsub(".", function(c)
    return ("%02x"):format(c:byte())
  end)
  local opened = require("qalam.ws").listen(token, { open = function() end, message = received, close = disconnected })
  -- `claude` portni muhitdan, kalitni esa shu fayldan oladi. Uni faqat egasi o'qiy oladi.
  local dir = (vim.env.CLAUDE_CONFIG_DIR or vim.fs.normalize("~/.claude")) .. "/ide"
  vim.fn.mkdir(dir, "p", tonumber("700", 8))
  -- Majburan o'chirilgan Qalam'dan qolganlari. Boshqa editorlarnikiga tegilmaydi.
  for name in vim.fs.dir(dir) do
    local ok, old = pcall(vim.json.decode, read(dir .. "/" .. name))
    if ok and type(old) == "table" and old.ideName == "Qalam" and not vim.uv.kill(old.pid, 0) then
      vim.uv.fs_unlink(dir .. "/" .. name)
    end
  end
  local path = ("%s/%d.lock"):format(dir, opened)
  local file = assert(vim.uv.fs_open(path, "w", tonumber("600", 8)))
  vim.uv.fs_write(file, vim.json.encode({
    pid = vim.fn.getpid(),
    workspaceFolders = { vim.uv.cwd() },
    ideName = "Qalam",
    transport = "ws",
    authToken = token,
  }))
  vim.uv.fs_close(file)
  port, lock = opened, path
end

--- Panelni ochadi. Ulanish serveri ishlamasa ham Claude oddiy dastur bo'lib ochiladi.
function M.start()
  local ok, err = pcall(listen)
  if not ok then
    warn("Claude bilan ulanish ishlamadi: " .. tostring(err))
  end
  ui.send("claude", { port = port or 0 })
end

--- Belgilangan qatorlarni yoki butun faylni Claude'ning kiritish maydoniga qo'shadi.
function M.send()
  local buf = api.nvim_get_current_buf()
  if not sendable(buf) then
    return warn("Bu fayl AI'ga yuborilmaydi")
  end
  local mention = { filePath = api.nvim_buf_get_name(buf) }
  if api.nvim_get_mode().mode:find("^[vV\22]") then
    local a, b = vim.fn.line("v"), vim.fn.line(".")
    mention.lineStart, mention.lineEnd = math.min(a, b) - 1, math.max(a, b) - 1
  end
  if vim.bo[buf].modified then
    warn("Fayl saqlanmagan: Claude diskdagi nusxasini o'qiydi")
  end
  mentions[#mentions + 1] = mention
  flush()
  M.start()
end

on("FocusGained", function()
  focused = true
end)
on("FocusLost", function()
  focused = false
end)
on("VimLeavePre", function()
  if lock then
    vim.uv.fs_unlink(lock)
  end
end)

return M
