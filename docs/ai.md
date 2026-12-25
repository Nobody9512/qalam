# AI qismi

Belgilar: **[R]** rasmiy hujjat, **[J]** jamoatchilik loyihasi, **[T]** hali
tekshirilishi kerak.

## 1. Claude Code paneli — tayyor (`nvim/lua/qalam/claude.lua`, `ws.lua`)
`claude` o'ng tomondagi ikkinchi terminal panelida ishlaydi. IDE ulanishini nvim ichidagi o'z
serverimiz bajaradi: WebSocket, faqat `127.0.0.1`, tasodifiy port va 128 bitli kalit.

- Kalit `~/.claude/ide/<port>.lock` faylida (huquqi 600), chiqishda o'chiriladi. `claude` portni
  `CLAUDE_CODE_SSE_PORT` orqali oladi. Server birinchi `Space a a`da ochiladi.
- Editordan: `selection_changed` (120 ms kechiktirib), `at_mentioned` (`Space a s`).
- Claude'dan: `openDiff` javobi foydalanuvchi qaroriga qadar ushlab turiladi. `FILE_SAVED`dan keyin
  faylni Claude'ning o'zi yozadi, tab `DIFF_REJECTED` yoki `close_tab` bilan yopiladi. Yana
  diagnostika, ochiq fayllar, saqlanganlik.
- `--permission-mode default` bilan ochiladi: `auto` rejimda Claude diff so'ramaydi (sinalgan).
- Ulangan paytda ochiq fayllar papkasi kuzatiladi: Claude yozgani darhol ko'rinadi. Saqlanmagan
  matn ustiga yozilmaydi, ogohlantirish chiqadi.
- Haqiqiy CLI 2.1.358 bilan sinalgan (2026-12-25): rad, qabul, panelda javob, `/exit`.
  Claude jarayoni ~220 MB RAM oladi.

**Xavf:** uchinchi tomon editorlari uchun rasmiy protokol hujjati topilmadi, CLI yangilanganda
buzilishi mumkin [J]. Shunda ham Claude oddiy terminal dasturi sifatida ishlayveradi.

## 2. Tab takliflari — tayyor (`nvim/lua/qalam/ai.lua`)
`copilot-language-server` nvim'ning LSP mijozi orqali ishlaydi, pluginsiz.

- **Kursor joyida:** `textDocument/inlineCompletion`, oxirgi harfdan 50 ms keyin. Eski so'rov
  bekor bo'ladi; taklifga mos yozilsa yangi so'rov ketmaydi. So'z o'rtasida so'ralmaydi,
  tugatish ro'yxati ochiq bo'lsa kutib turadi.
- **Keyingi tahrir:** `textDocument/copilotInlineEdit`, normal rejimda matn o'zgarganda yoki
  yozishdan chiqilganda. `didShowInlineEdit` yuborilmaydi: undan keyin server zanjirni uzadi
  (sinalgan: xabar bilan 5 variantning hammasi to'xtadi, xabarsiz 4 martadan 4 tasi davom etdi).
- **O'lchangan (2026-12-25):** taklif p50 390 ms, eng yomoni 1 s; keyingi tahrir 280–560 ms.
  RAM 270–360 MB, bo'sh turganda CPU 0. Yozish kechikishi p95 6,8 ms, AI'siz 6,5 ms.
- Maxfiy fayllar (`.env`, `*.pem`, `*.key`, `.ssh/`...) serverga ochilmaydi. Server ish
  papkasidagi boshqa fayllarni o'zi o'qishi yoki o'qimasligi tekshirilmagan [T].
- Kirish (login) oynasi yo'q: hisob bo'lmasa faqat xabar chiqadi.

## 3. Belgilab so'rash — tayyor (`nvim/lua/qalam/rewrite.lua`)
Belgilanadi → `Space a e` → ko'rsatma → natija kod ustida diff bo'lib chiqadi → `Enter` yoki `Esc`.

- `claude -p` stream-json rejimida, vositalarsiz (`--tools ""`), model `sonnet`. Bo'sh kesh
  papkasida ishlaydi: loyiha sozlamalari va hook'lari qo'shilmaydi.
- So'rovga belgilangan qatorlar va ikki tomondan 300 qatorgacha kod qo'shiladi.
- Matn boshqa yo'l bilan o'zgarsa yoki fayl almashsa taklif bekor bo'ladi.
- Diff chizish va qo'llash `diff.lua`da, Tab takliflari bilan umumiy.

## Obuna va tarqatish
- CLI standart holatda foydalanuvchining obuna logini bilan ishlaydi. Muhitda
  `ANTHROPIC_API_KEY` bo'lsa va tasdiqlangan bo'lsa, u ustun turadi [R].
- Dastur boshqalarga tarqatilsa, claude.ai loginini taklif qilish yoki
  foydalanuvchilarning obuna tokenlarini ishlatish mumkin emas [R]:
  https://code.claude.com/docs/en/legal-and-compliance . Tarqatishdan oldin
  Copilot shartlari ham o'qiladi.

## Manbalar
- https://code.claude.com/docs/en/cli-reference
- https://code.claude.com/docs/en/headless
- https://code.claude.com/docs/en/authentication
- https://github.com/coder/claudecode.nvim/blob/main/PROTOCOL.md
- https://www.npmjs.com/package/@github/copilot-language-server
