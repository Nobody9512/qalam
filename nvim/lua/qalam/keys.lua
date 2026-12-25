local ui = require("qalam.ui")
local actions = require("qalam.actions")
local ai = require("qalam.ai")

local function map(mode, lhs, rhs, opts)
  vim.keymap.set(mode, lhs, rhs, vim.tbl_extend("force", { silent = true }, opts or {}))
end
local function qalam(action)
  return function()
    ui.send("action", { name = action })
    ui.ready()
  end
end

-- Fokusni o'zgartirishi mumkin bo'lgan klavishlardan keyin Qalam javob kutadi va
-- keyingilarini ushlab turadi. Shunda nvim band bo'lsa ham `Space x x` matnga tushmaydi.
-- Bu rejimda hech narsaga bog'lanmagan bo'lsa, javobni shu yer beradi.
local gates = { ["<Space>"] = true, ["<C-P>"] = true }
vim.on_key(function(key, typed)
  -- Bitta klavish rejimga qarab ikki xil baytda keladi, nomi esa bir xil.
  if typed ~= "" and gates[vim.fn.keytrans(typed)] and vim.fn.keytrans(key) == vim.fn.keytrans(typed) then
    ui.ready()
  end
end)

-- Leader: keyingi klavishlarni Qalam'ning o'zi oladi.
map({ "n", "x" }, "<Space>", qalam("menu"))
map("n", "<C-p>", qalam("files"))

map("i", "jk", "<Esc>")
map({ "n", "i", "x" }, "<C-s>", function()
  vim.cmd.stopinsert()
  actions.save()
end)
map({ "n", "x" }, "j", "v:count == 0 ? 'gj' : 'j'", { expr = true })
map({ "n", "x" }, "k", "v:count == 0 ? 'gk' : 'k'", { expr = true })
map("n", "<Esc>", "<Cmd>nohlsearch<CR><Cmd>lua require('qalam.ai').dismiss()<CR><Esc>")
map("n", "<S-h>", "<Cmd>bprevious<CR>")
map("n", "<S-l>", "<Cmd>bnext<CR>")
map("n", "<A-j>", "<Cmd>move .+1<CR>==")
map("n", "<A-k>", "<Cmd>move .-2<CR>==")
map("x", "<A-j>", ":move '>+1<CR>gv=gv")
map("x", "<A-k>", ":move '<-2<CR>gv=gv")
map("x", "<", "<gv")
map("x", ">", ">gv")

-- O'chirilgan va almashtirilgan matn nusxa olinganning o'rnini egallamaydi. Register aniq
-- ko'rsatilsa (`"ad`), odatdagidek o'shanga tushadi. Kesib olish: belgilab `Ctrl+X`.
local default = { ['"'] = true, ["+"] = true, ["*"] = true }
for _, key in ipairs({ "d", "D", "c", "C", "s", "S", "x", "X", "<Del>" }) do
  map({ "n", "x" }, key, function()
    return (default[vim.v.register] and '"_' or "") .. key
  end, { expr = true })
end
-- Qatorni ko'chirish (`dd`, keyin `p`) uchun istisno: `dd` buferga tushadi.
map("n", "dd", "dd")
map("x", "p", "P")
map("x", "<C-x>", '"+d')

-- Ayrim o'chirishlarga register berib bo'lmaydi: snippet joyi ustidan yozish (Select rejimi)
-- va tashqaridan qo'yish. Ular paytida bufer uzib turiladi, keyin hammasi joyiga qaytadi.
local kept
local function keep()
  if not kept then
    kept = { clipboard = vim.o.clipboard }
    vim.o.clipboard = ""
    kept.unnamed = vim.fn.getreginfo('"')
  end
end
local function restore()
  if kept then
    vim.fn.setreg('"', kept.unnamed)
    vim.o.clipboard = kept.clipboard
    kept = nil
  end
end

vim.api.nvim_create_autocmd("ModeChanged", { pattern = "*:[sS\19]", callback = keep })
vim.api.nvim_create_autocmd("ModeChanged", {
  pattern = "[sS\19]:*",
  -- Matn rejim o'zgargandan keyin o'chiriladi, shuning uchun keyinroq tiklanadi.
  callback = vim.schedule_wrap(function()
    if not vim.api.nvim_get_mode().mode:find("^[sS\19]") then
      restore()
    end
  end),
})

local paste = vim.paste
vim.paste = function(lines, phase)
  if phase > 1 or not vim.api.nvim_get_mode().mode:find("^[vVsS\22\19]") then
    return paste(lines, phase)
  end
  keep()
  local ok, result = pcall(paste, lines, phase)
  restore()
  if not ok then
    error(result, 0)
  end
  return result
end

-- `:q` va shunga o'xshashlar dasturni emas, faylni yopadi. Hammasidan chiqish: `Ctrl+Q`, `:qa`.
map("c", "<CR>", function()
  if vim.fn.getcmdtype() == ":" then
    local line = vim.fn.getcmdline()
    local cmd, bang = line:match("^[%s:]*(%l+)(!?)%s*$")
    if cmd and actions.closes[cmd] ~= nil then
      vim.fn.histadd(":", line)
      return ("<C-\\><C-n><Cmd>lua require('qalam.actions').close('%s', %s)<CR>"):format(cmd, bang == "!")
    end
  end
  return "<CR>"
end, { expr = true })
map("n", "ZZ", function()
  actions.close("x", false)
end)
map("n", "ZQ", function()
  actions.close("q", true)
end)

map("n", "gd", actions.definition)
map("n", "gy", actions.type_definition)
map("n", "gI", actions.implementation)
map("n", "gr", actions.references, { nowait = true })
map("n", "K", actions.hover)

-- AI taklifi ko'rinib tursa, `Tab` uni qabul qiladi, bo'lmasa o'z ishini qiladi.
local accept = "<Cmd>lua require('qalam.ai').accept()<CR>"
map("n", "<Tab>", function()
  return ai.ready() and accept or "<Tab>"
end, { expr = true })

-- Kod tugatish oynasi: Tab va Enter tanlaydi.
local function pum(accept, otherwise)
  return function()
    if vim.fn.pumvisible() == 1 then
      return vim.fn.complete_info({ "selected" }).selected >= 0 and "<C-y>" or accept
    end
    return otherwise()
  end
end
map("i", "<Tab>", pum("<C-n><C-y>", function()
  if ai.ready() then
    return "<C-g>u" .. accept
  end
  if vim.snippet.active({ direction = 1 }) then
    return "<Cmd>lua vim.snippet.jump(1)<CR>"
  end
  return "<Tab>"
end), { expr = true })
map({ "i", "s" }, "<S-Tab>", function()
  if vim.snippet.active({ direction = -1 }) then
    return "<Cmd>lua vim.snippet.jump(-1)<CR>"
  end
  return "<S-Tab>"
end, { expr = true })
map("s", "<Tab>", "<Cmd>lua vim.snippet.jump(1)<CR>")

-- Juft qavs va qo'shtirnoqlar.
local pairs_of = { ["("] = ")", ["["] = "]", ["{"] = "}" }
local function around()
  local col = vim.fn.col(".")
  local line = vim.api.nvim_get_current_line()
  return line:sub(col - 1, col - 1), line:sub(col, col)
end
for open, close in pairs(pairs_of) do
  map("i", open, function()
    local _, after = around()
    -- So'z oldida juftlanmaydi: `(foo` yozishga xalaqit beradi.
    return after:match("[%w_]") and open or open .. close .. "<C-g>U<Left>"
  end, { expr = true })
  map("i", close, function()
    local _, after = around()
    return after == close and "<C-g>U<Right>" or close
  end, { expr = true })
end
for _, quote in ipairs({ '"', "'", "`" }) do
  map("i", quote, function()
    local before, after = around()
    if after == quote then
      return "<C-g>U<Right>"
    end
    if before:match("[%w_'\"`\\\128-\255]") or after:match("[%w_]") then
      return quote
    end
    return quote .. quote .. "<C-g>U<Left>"
  end, { expr = true })
end
map("i", "<BS>", function()
  local before, after = around()
  local pair = before ~= "" and (pairs_of[before] == after or (before == after and before:match("[\"'`]")))
  return pair and "<BS><Del>" or "<BS>"
end, { expr = true })
map("i", "<CR>", pum("<C-e><CR>", function()
  local before, after = around()
  if before ~= "" and pairs_of[before] == after then
    return "<CR><C-o>O"
  end
  return "<CR>"
end), { expr = true })
