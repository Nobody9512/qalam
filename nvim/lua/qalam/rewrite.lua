-- Belgilangan kodni ko'rsatma bo'yicha o'zgartirish (`Space a e`). O'rnatilgan `claude`
-- ishlaydi; matn faqat `Enter`dan keyin o'zgaradi.
local on = require("qalam.options").on
local diff = require("qalam.diff")
local api = vim.api
local M = {}

local ns = api.nvim_create_namespace("qalam.rewrite")
local MODEL = "sonnet"
-- Katta faylda belgilangan joyning atrofi yetadi.
local AROUND = 300
local SYSTEM = [[You edit code inside a text editor. The user gives a file, the lines selected in it and an instruction.
Reply with only the new text for the selected lines, exactly as it must appear in the file: keep the indentation and the style of the file.
No markdown fences, no explanations, no text from outside the selection.
If the selection is empty, reply with the lines to insert there.]]

local job -- { process, buf, from, to, old, text, hunks, sent, exited }

local function warn(message)
  vim.notify(message, vim.log.levels.WARN)
end

local function stop(process)
  if process and not process:is_closing() then
    process:kill("sigterm")
  end
end

local function finish()
  local current = job
  job = nil
  if not current then
    return
  end
  stop(current.process)
  if api.nvim_buf_is_valid(current.buf) then
    api.nvim_buf_clear_namespace(current.buf, ns, 0, -1)
    for _, key in ipairs({ "<CR>", "<Tab>", "<Esc>" }) do
      pcall(vim.keymap.del, "n", key, { buffer = current.buf })
    end
  end
end

--- Model ba'zan javobni baribir ``` ichiga oladi.
local function result_lines(text)
  text = text:gsub("^%s*\n", ""):gsub("%s+$", "")
  local inner = text:match("^```[^\n]*\n(.*)\n?```$")
  text = (inner or text):gsub("\n$", "")
  return text == "" and {} or vim.split(text, "\n", { plain = true })
end

local function draw()
  api.nvim_buf_clear_namespace(job.buf, ns, 0, -1)
  if job.hunks then
    return diff.draw(ns, job.hunks)
  end
  if #job.old > 0 then
    api.nvim_buf_set_extmark(job.buf, ns, job.from, 0, {
      end_row = job.to, hl_group = "QalamPending", hl_eol = true,
    })
  end
  local anchor = job.from + math.max(#job.old, 1) - 1
  api.nvim_buf_set_extmark(job.buf, ns, job.from, 0, {
    virt_text = { { "  ● Claude ", "QalamJump" } }, virt_text_pos = "eol",
  })
  if job.text ~= "" then
    diff.below(ns, anchor, result_lines(job.text))
  end
end

local function done(result)
  if not result or result.is_error then
    finish()
    return warn("Claude: " .. (result and result.result or "javob kelmadi"))
  end
  local hunks = diff.hunks(job.old, result_lines(result.result or ""), job.from)
  if #hunks == 0 then
    finish()
    return warn("Claude: o'zgarish yo'q")
  end
  job.hunks = hunks
  draw()
  diff.reveal(hunks)
end

--- `claude` ko'rsatma yozilayotganda ishga tushib turadi: javob ertaroq boshlanadi.
local function spawn(handle)
  local rest = ""
  local dir = vim.fn.stdpath("cache") .. "/claude"
  vim.fn.mkdir(dir, "p")
  local result
  local ok, process = pcall(vim.system, {
    "claude", "-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose",
    "--include-partial-messages", "--tools", "", "--strict-mcp-config", "--setting-sources", "",
    "--disable-slash-commands", "--no-session-persistence", "--model", MODEL, "--system-prompt", SYSTEM,
  }, {
    stdin = true,
    -- Loyiha papkasi emas: uning sozlamalari va hook'lari bu yerda kerak emas.
    cwd = dir,
    stdout = function(_, chunk)
      if not chunk then
        return
      end
      rest = rest .. chunk
      local text = ""
      while true do
        local line, tail = rest:match("^([^\n]*)\n(.*)$")
        if not line then
          break
        end
        rest = tail
        local decoded, message = pcall(vim.json.decode, line)
        if decoded and message.type == "result" then
          result = message
        elseif decoded and message.type == "stream_event" then
          local delta = message.event.delta
          text = text .. (type(delta) == "table" and delta.type == "text_delta" and delta.text or "")
        end
      end
      if text ~= "" then
        vim.schedule(function()
          handle("text", text)
        end)
      end
    end,
  }, vim.schedule_wrap(function(out)
    if not result and out.stderr and vim.trim(out.stderr) ~= "" then
      result = { is_error = true, result = vim.trim(out.stderr) }
    end
    handle("done", result)
  end))
  return ok and process or nil
end

local function message(instruction)
  local count = api.nvim_buf_line_count(job.buf)
  local first, last = math.max(job.from - AROUND, 0), math.min(job.to + AROUND, count)
  local get = function(from, to)
    return table.concat(api.nvim_buf_get_lines(job.buf, from, to, false), "\n")
  end
  return table.concat({
    ("File: %s (%s)"):format(vim.fn.fnamemodify(api.nvim_buf_get_name(job.buf), ":."), vim.bo[job.buf].filetype),
    "<before>", get(first, job.from), "</before>",
    "<selected>", table.concat(job.old, "\n"), "</selected>",
    "<after>", get(job.to, last), "</after>",
    "Instruction: " .. instruction,
  }, "\n")
end

local function accept()
  if not job or not job.hunks then
    return
  end
  local hunks = job.hunks
  finish()
  diff.apply(hunks)
end

--- Visual rejimda belgilangan qatorlar, aks holda joriy qator.
function M.start()
  finish()
  local mode = api.nvim_get_mode().mode
  local from, to = vim.fn.line("."), vim.fn.line(".")
  if mode:find("^[vV\22]") then
    from, to = math.min(from, vim.fn.line("v")), math.max(to, vim.fn.line("v"))
    vim.cmd.normal({ vim.keycode("<Esc>"), bang = true })
  end
  if not vim.bo.modifiable then
    return warn("Bu oynada tahrirlab bo'lmaydi")
  end
  if not require("qalam.ai").allowed(0) and api.nvim_buf_get_name(0) ~= "" then
    return warn("Bu fayl AI'ga yuborilmaydi")
  end
  local buf = api.nvim_get_current_buf()
  local mine = { buf = buf, from = from - 1, to = to, text = "" }
  mine.old = api.nvim_buf_get_lines(buf, mine.from, to, false)
  mine.process = spawn(function(kind, value)
    if job ~= mine then
      return
    end
    if not mine.sent then
      mine.exited = true
      return
    end
    if kind == "done" then
      return done(value)
    end
    mine.text = mine.text .. value
    draw()
  end)
  if not mine.process then
    return warn("`claude` topilmadi")
  end
  job = mine
  api.nvim_buf_set_extmark(buf, ns, mine.from, 0, { end_row = to, hl_group = "QalamPending", hl_eol = true })
  vim.ui.input({ prompt = "Claude: " }, function(instruction)
    if job ~= mine then
      return
    end
    if not instruction or not instruction:find("%S") then
      return finish()
    end
    mine.sent = true
    if mine.exited then
      return done(nil)
    end
    mine.process:write(vim.json.encode({
      type = "user",
      message = { role = "user", content = message(instruction) },
    }) .. "\n")
    mine.process:write(nil)
    for _, key in ipairs({ "<CR>", "<Tab>" }) do
      vim.keymap.set("n", key, accept, { buffer = buf, silent = true, nowait = true })
    end
    vim.keymap.set("n", "<Esc>", finish, { buffer = buf, silent = true, nowait = true })
    draw()
  end)
end

-- Matn boshqa yo'l bilan o'zgarsa yoki fayl almashsa, taklif endi mos emas.
on({ "TextChanged", "TextChangedI", "InsertEnter", "BufLeave", "VimLeavePre" }, function(ev)
  if job and ev.buf == job.buf then
    finish()
  end
end)

return M
