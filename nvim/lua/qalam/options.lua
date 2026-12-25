local o = vim.o

vim.g.mapleader = " "
o.number = true
o.relativenumber = true
o.signcolumn = "yes"
o.cursorline = true
o.wrap = false
o.scrolloff = 4
o.sidescrolloff = 8
o.expandtab = true
o.shiftwidth = 4
o.tabstop = 4
o.shiftround = true
o.smartindent = true
o.ignorecase = true
o.smartcase = true
o.splitright = true
o.splitbelow = true
o.undofile = true
o.confirm = true
o.updatetime = 250
o.timeoutlen = 400
o.clipboard = "unnamedplus"
o.termguicolors = true
o.winborder = "rounded"
o.completeopt = "menuone,noinsert,fuzzy"
o.complete = ".,w,b"
o.pumheight = 12
o.jumpoptions = "view"
o.wildmode = "noselect:lastused,full"
o.wildignorecase = true
vim.g.loaded_netrw = 1
vim.g.loaded_netrwPlugin = 1
o.grepprg = "rg --vimgrep"
vim.opt.fillchars = { eob = " ", diff = "╱", fold = " " }
vim.opt.diffopt:append({ "algorithm:histogram", "linematch:60" })
vim.opt.shortmess:append("IcW")

-- Tablar, holat qatori, buyruq qatori va xabarlarni Qalam o'zi chizadi.
o.showtabline = 0
o.laststatus = 0
-- Faqat pastga bo'lingan oynalar orasida ko'rinadi.
o.statusline = " %{expand('%:t')}%{&modified ? ' ●' : ''}"
o.showmode = false
o.ruler = true
o.rulerformat = "%l:%v"

local group = vim.api.nvim_create_augroup("qalam", {})
local function on(events, callback, pattern)
  vim.api.nvim_create_autocmd(events, { group = group, pattern = pattern, callback = callback })
end

-- Ikki bo'shliqli tillar.
on("FileType", function(ev)
  vim.bo[ev.buf].shiftwidth = 2
  vim.bo[ev.buf].tabstop = 2
end, {
  "javascript", "javascriptreact", "typescript", "typescriptreact",
  "json", "jsonc", "html", "css", "yaml", "lua",
})

-- Fayl boshqacha yozilgan bo'lsa, uning o'z uslubi ustun (.editorconfig bundan ham ustun).
on("BufReadPost", function(ev)
  if vim.b[ev.buf].editorconfig and vim.b[ev.buf].editorconfig.indent_style then
    return
  end
  for _, line in ipairs(vim.api.nvim_buf_get_lines(ev.buf, 0, 200, false)) do
    if line:match("^\t") then
      vim.bo[ev.buf].expandtab = false
      return
    end
    local spaces = line:match("^( +)[^ *]")
    if spaces and (#spaces == 2 or #spaces == 4) then
      local width = #spaces
      vim.schedule(function()
        if vim.api.nvim_buf_is_valid(ev.buf) then
          vim.bo[ev.buf].shiftwidth = width
          vim.bo[ev.buf].tabstop = width
        end
      end)
      return
    end
  end
end)

-- Sintaksis: grammatika yo'q bo'lsa nvim'ning eski `syntax` ranglari qoladi.
on("FileType", function(ev)
  local size = vim.fn.getfsize(vim.api.nvim_buf_get_name(ev.buf))
  if size < 2 * 1024 * 1024 then
    pcall(vim.treesitter.start, ev.buf)
  end
end)
vim.treesitter.language.register("json", "jsonc")
vim.treesitter.language.register("tsx", "typescriptreact")
vim.treesitter.language.register("javascript", "javascriptreact")
vim.treesitter.language.register("bash", { "sh", "zsh" })

-- Buyruq yozilayotganda takliflar o'zi chiqadi.
on("CmdlineChanged", function()
  if #vim.fn.getcmdline() > 1 then
    vim.fn.wildtrigger()
  end
end, ":")

on("TextYankPost", function()
  vim.hl.hl_op({ higroup = "Visual", timeout = 150 })
end)

-- Fayl oxirgi marta qayerda yopilgan bo'lsa, o'sha qatorda ochiladi.
on("BufReadPost", function(ev)
  local mark = vim.api.nvim_buf_get_mark(ev.buf, '"')
  if mark[1] > 1 and mark[1] <= vim.api.nvim_buf_line_count(ev.buf) then
    pcall(vim.api.nvim_win_set_cursor, 0, mark)
  end
end)

-- Terminaldagi dastur (masalan Claude) faylni o'zgartirgan bo'lsa, qayta o'qiladi.
on({ "FocusGained", "BufEnter" }, function()
  if vim.fn.getcmdwintype() == "" and vim.bo.buftype == "" then
    vim.cmd("silent! checktime")
  end
end)

return { on = on }
