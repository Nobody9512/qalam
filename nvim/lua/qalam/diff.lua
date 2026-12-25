-- Taklif qilingan o'zgarishni matn ustida ko'rsatish: eskisi qizil, yangisi ostida yashil.
local api = vim.api
local M = {}

function M.tabs(text)
  return (text:gsub("\t", (" "):rep(vim.bo.tabstop)))
end

--- Ikki qatorning bir-biridan farq qiladigan oralig'i (birinchi qator bo'yicha).
local function changed_span(old, new)
  local from, to, new_to = 1, #old, #new
  while from <= to and from <= new_to and old:byte(from) == new:byte(from) do
    from = from + 1
  end
  while to >= from and new_to >= from and old:byte(to) == new:byte(new_to) do
    to, new_to = to - 1, new_to - 1
  end
  return vim.str_utf_start(old .. " ", from) + from - 1, to + (to > 0 and vim.str_utf_end(old, to) or 0)
end

--- `row` — `old` boshlanadigan qator (0 dan).
function M.hunks(old, new, row)
  local text = function(lines)
    return #lines > 0 and table.concat(lines, "\n") .. "\n" or ""
  end
  local hunks = {}
  for _, h in ipairs(vim.text.diff(text(old), text(new), { result_type = "indices" })) do
    local a, count_a, b, count_b = unpack(h)
    hunks[#hunks + 1] = {
      row = row + (count_a == 0 and a or a - 1),
      -- Yangi matndagi o'rni.
      at = count_b == 0 and b or b - 1,
      old = vim.list_slice(old, a, a + count_a - 1),
      new = vim.list_slice(new, b, b + count_b - 1),
    }
  end
  return hunks
end

function M.below(ns, row, lines)
  local virtual = {}
  for _, text in ipairs(lines) do
    virtual[#virtual + 1] = { { M.tabs(text), "QalamNew" } }
  end
  api.nvim_buf_set_extmark(0, ns, math.max(row, 0), 0, {
    virt_lines = virtual,
    virt_lines_above = row < 0,
    virt_lines_overflow = "scroll",
  })
end

function M.draw(ns, hunks)
  for _, hunk in ipairs(hunks) do
    for i, old in ipairs(hunk.old) do
      local from, to = 0, #old
      if #hunk.old == #hunk.new then
        from, to = changed_span(old, hunk.new[i])
      end
      api.nvim_buf_set_extmark(0, ns, hunk.row + i - 1, from, { end_col = to, hl_group = "QalamOld" })
    end
    if #hunk.new > 0 then
      M.below(ns, hunk.row + #hunk.old - 1, hunk.new)
    end
  end
end

--- Butun fayl taklifi: matn yangisi, o'chirilgan qatorlar orasida qizil bo'lib ko'rinadi.
function M.review(ns, hunks)
  api.nvim_buf_clear_namespace(0, ns, 0, -1)
  local top = 0
  for _, hunk in ipairs(hunks) do
    for i = 0, #hunk.new - 1 do
      api.nvim_buf_set_extmark(0, ns, hunk.at + i, 0, { line_hl_group = "QalamNew" })
    end
    if #hunk.old > 0 then
      local lines = {}
      for _, text in ipairs(hunk.old) do
        lines[#lines + 1] = { { M.tabs(text) .. " ", "QalamOld" } }
      end
      api.nvim_buf_set_extmark(0, ns, math.max(hunk.at - 1, 0), 0, {
        virt_lines = lines,
        virt_lines_above = hunk.at == 0,
        virt_lines_overflow = "scroll",
      })
      top = hunk.at == 0 and #lines or top
    end
  end
  if hunks[1] then
    local line = math.min(hunks[1].at + 1, api.nvim_buf_line_count(0))
    api.nvim_win_set_cursor(0, { line, 0 })
    vim.cmd("normal! zz")
  end
  if top > 0 and vim.fn.line("w0") == 1 then
    -- Birinchi qator ustidagi o'chirilganlar aks holda ekrandan tashqarida qoladi.
    vim.fn.winrestview({ topfill = top })
  end
end

--- Keyingi (`1`) yoki oldingi (`-1`) o'zgarish.
function M.jump(hunks, step)
  local line = vim.fn.line(".")
  for i = step > 0 and 1 or #hunks, step > 0 and #hunks or 1, step do
    local target = math.min(hunks[i].at + 1, api.nvim_buf_line_count(0))
    if (target - line) * step > 0 then
      return api.nvim_win_set_cursor(0, { target, 0 })
    end
  end
end

--- Birinchi o'zgargan joy ekranda bo'lmasa, kursor o'sha yerga boradi.
function M.reveal(hunks)
  local line = math.min(hunks[1].row + 1, api.nvim_buf_line_count(0))
  if line < vim.fn.line("w0") or line > vim.fn.line("w$") then
    vim.cmd("normal! m'")
    api.nvim_win_set_cursor(0, { line, 0 })
    vim.cmd("normal! zz")
  end
end

--- Kursor birinchi bo'lakning oxirida qoladi.
function M.apply(hunks)
  for i = #hunks, 1, -1 do
    local hunk = hunks[i]
    api.nvim_buf_set_lines(0, hunk.row, hunk.row + #hunk.old, false, hunk.new)
  end
  local first = hunks[1]
  local row = math.min(first.row + math.max(#first.new, 1), api.nvim_buf_line_count(0))
  local line = api.nvim_buf_get_lines(0, row - 1, row, false)[1] or ""
  api.nvim_win_set_cursor(0, { row, #line:match("^%s*") })
end

return M
