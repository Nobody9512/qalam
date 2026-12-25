# Qalam — loyiha konteksti

Tez va yengil kod editori: Rust oynasi va o'z interfeysimiz, ichida yashirin yadro
bo'lib Neovim, yonida terminal va Claude Code. "Qalam" — vaqtinchalik nom.

Falsafa: **kodni foydalanuvchi o'zi ko'radi va yozadi, AI yonida yordam beradi.**
Agent platformasi emas.

## Sessiya boshida
1. `docs/STATUS.md` — qayerda to'xtaganmiz va keyingi qadam.
2. `docs/reja.md` — joriy bosqich va uning tayyorlik shartlari.
3. Kod yozishdan oldin `docs/arxitektura.md`; AI qismida `docs/ai.md`.
4. Qaror o'zgartirishdan oldin `docs/qarorlar.md`: sababi o'sha yerda.

Sessiya oxirida `docs/STATUS.md`ni yangila. Yangi qaror → `docs/qarorlar.md`.

## Buzilmas qoidalar
- **Tezlik birinchi.** Tezlik yoki RAM byudjetini (`docs/talablar.md`) buzadigan
  funksiya qo'shilmaydi yoki o'chiriladigan qilinadi. Raqamlar o'lchanadi,
  taxmin qilinmaydi.
- **UI thread bloklanmaydi.** nvim, PTY, tarmoq va disk alohida threadlarda.
- **Ish yo'q bo'lsa kadr chizilmaydi.** Bo'sh turganda CPU ~0%.
- **nvim — yashirin yadro, pluginlarsiz** (`docs/qarorlar.md` #14). Matn, vim
  klavishlari, undo, LSP va treesitter nvim'niki; ko'rinadigan hamma narsa `src/ui/`da.
- **nvim'ning o'zida bor narsani qayta yozmaymiz**, plugin ham qo'shmaymiz.
- **Linux va macOS teng.** OS'ga bog'liq kod faqat `src/platform/` ichida.
  Mac'da ishga tushirilmagan narsa "Mac'da ishlaydi" deyilmaydi.
- Foydalanuvchining `~/.config/nvim` papkasi o'qilmaydi va o'zgartirilmaydi.
- Electron, webview va plugin tizimi yo'q.
- Yangi dependency — faqat asosli bo'lsa, sababi commit xabarida.
- Interfeysda tushuntirish matnlari yo'q; ular README'da.

## Buyruqlar
- `scripts/parsers.sh` — bir marta: treesitter parserlarini yig'adi.
- `cargo run --release -- [fayl yoki papka]`
- `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt`
- `QALAM_PERF=1` — yopilganda kechikish hisobotini chiqaradi; `QALAM_PERF=bench` —
  o'zi yozib o'lchaydi (~14 s), saqlamasdan yopiladi.
- `QALAM_NVIM=/yo'l/nvim` — boshqa nvim.
