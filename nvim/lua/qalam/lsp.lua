-- LSP serverlari oddiy dasturlar: PATH'dan, topilmasa mason o'rnatganlaridan olinadi.
vim.env.PATH = vim.env.PATH .. ":" .. vim.fn.expand("~/.local/share/nvim/mason/bin")

local js = { "javascript", "javascriptreact", "typescript", "typescriptreact" }
local js_hints = {
  parameterNames = { enabled = "literals" },
  functionLikeReturnTypes = { enabled = true },
}
local servers = {
  basedpyright = {
    cmd = { "basedpyright-langserver", "--stdio" },
    filetypes = { "python" },
    root_markers = { "pyrightconfig.json", "pyproject.toml", "setup.py", "requirements.txt", ".git" },
    settings = {
      basedpyright = {
        analysis = {
          typeCheckingMode = "standard",
          diagnosticMode = "openFilesOnly",
          autoSearchPaths = true,
          useLibraryCodeForTypes = true,
        },
      },
    },
  },
  ruff = {
    cmd = { "ruff", "server" },
    filetypes = { "python" },
    root_markers = { "pyproject.toml", "ruff.toml", ".ruff.toml", ".git" },
  },
  vtsls = {
    cmd = { "vtsls", "--stdio" },
    filetypes = js,
    root_markers = { "tsconfig.json", "jsconfig.json", "package.json", ".git" },
    settings = { typescript = { inlayHints = js_hints }, javascript = { inlayHints = js_hints } },
  },
  tailwindcss = {
    cmd = { "tailwindcss-language-server", "--stdio" },
    filetypes = { "html", "css", "javascriptreact", "typescriptreact" },
    root_markers = { "tailwind.config.js", "tailwind.config.ts", "tailwind.config.cjs" },
    workspace_required = true,
  },
  phpactor = {
    cmd = { "phpactor", "language-server" },
    filetypes = { "php" },
    root_markers = { "composer.json", ".phpactor.json", ".git" },
  },
  gopls = {
    cmd = { "gopls" },
    filetypes = { "go", "gomod", "gowork" },
    root_markers = { "go.work", "go.mod", ".git" },
  },
  jsonls = {
    cmd = { "vscode-json-language-server", "--stdio" },
    filetypes = { "json", "jsonc" },
    root_markers = { ".git" },
    init_options = { provideFormatter = true },
  },
  rust_analyzer = {
    cmd = { "rust-analyzer" },
    filetypes = { "rust" },
    root_markers = { "Cargo.toml" },
  },
}
for name, config in pairs(servers) do
  -- O'rnatilmagan server jim o'tkazib yuboriladi.
  if vim.fn.executable(config.cmd[1]) == 1 then
    vim.lsp.config(name, config)
    vim.lsp.enable(name)
  end
end

local signs = { "", "", "", "" }
vim.diagnostic.config({
  severity_sort = true,
  virtual_text = { spacing = 4, prefix = "●" },
  signs = { text = signs },
  float = { source = "if_many" },
  update_in_insert = false,
})

local letters = {}
for c in ("abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ_"):gmatch(".") do
  letters[#letters + 1] = c
end

local on = require("qalam.options").on
on("LspAttach", function(ev)
  local client = assert(vim.lsp.get_client_by_id(ev.data.client_id))
  if client.name == "ruff" then
    -- Hover basedpyright'dan olinadi.
    client.server_capabilities.hoverProvider = false
  end
  local completion = client.server_capabilities.completionProvider
  if completion then
    -- Tugatish har harfda so'raladi; javob kutilayotganda yozish to'xtamaydi.
    completion.triggerCharacters = vim.list_extend(completion.triggerCharacters or {}, letters)
    vim.lsp.completion.enable(true, client.id, ev.buf, { autotrigger = true })
    vim.bo[ev.buf].autocomplete = false
  end
  if client:supports_method("textDocument/inlayHint") then
    vim.lsp.inlay_hint.enable(true, { bufnr = ev.buf })
  end
end)

-- LSP yo'q fayllarda so'zlar ochiq fayllardan olinadi.
on("FileType", function(ev)
  local has_lsp = #vim.lsp.get_clients({ bufnr = ev.buf, method = "textDocument/completion" }) > 0
  vim.bo[ev.buf].autocomplete = not has_lsp and vim.bo[ev.buf].buftype == ""
end)
