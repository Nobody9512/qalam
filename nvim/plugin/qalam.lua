-- Qalam ichidagi nvim shu yerdan sozlanadi. Tashqi plugin yo'q.
vim.loader.enable()
require("qalam.options")
require("qalam.keys")
require("qalam.lsp")
require("qalam.git")
require("qalam.claude")
require("qalam.state")
vim.cmd.colorscheme("samarqand")
