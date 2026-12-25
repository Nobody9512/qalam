-- WebSocket server: faqat 127.0.0.1 va faqat to'g'ri kalit bilan (RFC 6455, siqishsiz).
local bit, ffi = require("bit"), require("ffi")
local band, bor, bxor, rol = bit.band, bit.bor, bit.bxor, bit.rol
local M = {}

local MAX = 64 * 1024 * 1024

local function be32(n)
  return string.char(band(bit.rshift(n, 24), 255), band(bit.rshift(n, 16), 255), band(bit.rshift(n, 8), 255), band(n, 255))
end

--- Faqat WebSocket salomlashuvi uchun: nvim'da SHA-1 yo'q.
function M.sha1(text)
  local h0, h1, h2, h3, h4 = 0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0
  local data = text .. "\128" .. ("\0"):rep((55 - #text) % 64) .. be32(0) .. be32(#text * 8)
  for chunk = 1, #data, 64 do
    local w = {}
    for i = 0, 15 do
      local a, b, c, d = data:byte(chunk + i * 4, chunk + i * 4 + 3)
      w[i] = bor(bit.lshift(a, 24), bit.lshift(b, 16), bit.lshift(c, 8), d)
    end
    for i = 16, 79 do
      w[i] = rol(bxor(w[i - 3], w[i - 8], w[i - 14], w[i - 16]), 1)
    end
    local a, b, c, d, e = h0, h1, h2, h3, h4
    for i = 0, 79 do
      local f, k
      if i < 20 then
        f, k = bor(band(b, c), band(bit.bnot(b), d)), 0x5A827999
      elseif i < 40 then
        f, k = bxor(b, c, d), 0x6ED9EBA1
      elseif i < 60 then
        f, k = bor(band(b, c), band(b, d), band(c, d)), 0x8F1BBCDC
      else
        f, k = bxor(b, c, d), 0xCA62C1D6
      end
      a, b, c, d, e = bit.tobit(rol(a, 5) + f + e + k + w[i]), a, rol(b, 30), c, d
    end
    h0, h1, h2 = bit.tobit(h0 + a), bit.tobit(h1 + b), bit.tobit(h2 + c)
    h3, h4 = bit.tobit(h3 + d), bit.tobit(h4 + e)
  end
  return be32(h0) .. be32(h1) .. be32(h2) .. be32(h3) .. be32(h4)
end

local function encode(opcode, payload)
  local size, head = #payload, nil
  if size < 126 then
    head = string.char(128 + opcode, size)
  elseif size < 65536 then
    head = string.char(128 + opcode, 126, bit.rshift(size, 8), band(size, 255))
  else
    head = string.char(128 + opcode, 127) .. be32(0) .. be32(size)
  end
  return head .. payload
end

--- Bitta to'liq kadr: `oxirgimi, tur, matn, qolgani`. Hali kelmagan bo'lsa `nil`, buzuq bo'lsa `false`.
function M.decode(data)
  local b1, b2 = data:byte(1, 2)
  if not b2 then
    return nil
  end
  local size, at = band(b2, 127), 3
  -- Mijoz kadri doim niqoblangan bo'ladi, siqish esa kelishilmagan.
  if b2 < 128 or band(b1, 112) ~= 0 then
    return false
  end
  local extra = size == 126 and 2 or size == 127 and 8 or 0
  if #data < 1 + extra + 5 then
    return nil
  end
  if extra > 0 then
    size = 0
    for i = at, at + extra - 1 do
      size = size * 256 + data:byte(i)
    end
    at = at + extra
  end
  if size > MAX then
    return false
  end
  if #data < at + 3 + size then
    return nil
  end
  local mask = { data:byte(at, at + 3) }
  local out = ffi.new("uint8_t[?]", size + 1)
  ffi.copy(out, data:sub(at + 4, at + 3 + size), size)
  for i = 0, size - 1 do
    out[i] = bxor(out[i], mask[i % 4 + 1])
  end
  return b1 >= 128, band(b1, 15), ffi.string(out, size), data:sub(at + 4 + size)
end

local function headers(text)
  local found = {}
  for name, value in text:gmatch("\r\n([^:\r\n]+):[ \t]*([^\r\n]*)") do
    found[name:lower()] = value
  end
  return found
end

--- `on`: { open(client), message(client, text), close(client) }. Port raqamini qaytaradi.
function M.listen(token, on)
  local server = assert(vim.uv.new_tcp())
  assert(server:bind("127.0.0.1", 0))
  assert(server:listen(8, function(err)
    if err then
      return
    end
    local socket = assert(vim.uv.new_tcp())
    server:accept(socket)
    local client, data, parts, open = {}, "", {}, false
    local function finish()
      if not socket:is_closing() then
        socket:close()
        if open then
          vim.schedule(function()
            on.close(client)
          end)
        end
      end
    end
    client.close = finish
    function client.send(text)
      if not socket:is_closing() then
        socket:write(encode(1, text))
      end
    end
    local function greet()
      local head, rest = data:match("^(.-\r\n)\r\n(.*)$")
      if not head then
        return #data > 16384 and finish()
      end
      local h = headers(head)
      if h["x-claude-code-ide-authorization"] ~= token or not h["sec-websocket-key"] then
        socket:write("HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\n\r\n", finish)
        return
      end
      local answer = {
        "HTTP/1.1 101 Switching Protocols", "Upgrade: websocket", "Connection: Upgrade",
        "Sec-WebSocket-Accept: "
          .. vim.base64.encode(M.sha1(h["sec-websocket-key"] .. "258EAFA5-E914-47DA-95CA-C5AB0DC85B11")),
      }
      local protocol = (h["sec-websocket-protocol"] or ""):match("^[^,%s]+")
      if protocol then
        answer[#answer + 1] = "Sec-WebSocket-Protocol: " .. protocol
      end
      socket:write(table.concat(answer, "\r\n") .. "\r\n\r\n")
      open, data = true, rest
      vim.schedule(function()
        on.open(client)
      end)
    end
    local function read()
      while not socket:is_closing() do
        local last, opcode, text, rest = M.decode(data)
        if last == nil then
          return
        elseif last == false and opcode == nil then
          return finish()
        end
        data = rest
        if opcode == 8 then
          socket:write(encode(8, text:sub(1, 2)), finish)
          return
        elseif opcode == 9 then
          socket:write(encode(10, text))
        elseif opcode <= 2 then
          parts[#parts + 1] = text
          if last then
            local message = table.concat(parts)
            parts = {}
            vim.schedule(function()
              on.message(client, message)
            end)
          end
        end
      end
    end
    socket:read_start(function(failed, chunk)
      if failed or not chunk then
        return finish()
      end
      data = data .. chunk
      if not open then
        greet()
      end
      if open then
        read()
      end
    end)
  end))
  return server:getsockname().port
end

return M
