# Joriy holat

**Yangilangan:** 2026-12-25
**Bosqich:** 1b, 3 va 4-bosqichlar Linux'da yozildi va sinaldi; 2-bosqich (Mac) qoldi.

## Keyingi qadam
2-bosqich: Mac'da ochilgan sessiyada.

## Nima tekshirildi
Virtual ekranda haqiqiy klavishlar, sichqoncha va skrinshot bilan: fayl paneli (ochish,
yaratish, nomini o'zgartirish, git ranglari), tablar, fayl va matn qidiruvi (21 ming
fayl), menyu, kod tugatish (Python, PHP), xatolar (Python, TypeScript), `gd`, `K`, nom
o'zgartirish, buyruq qatori, qidiruv, xabarlar, git belgilari, diff, qaytarish,
terminal, `:restart`, juda tez bosilgan klavishlar (5–20 ms) va band nvim, kirill
klaviatura (menyu va panel), bo'lingan oyna, tuzatish takliflari ro'yxati, saqlanmagan fayl haqidagi savollar, swap ogohlantirishi.

**Sinalmagan:** Go (`gopls`), formatlash, tuzatish taklifini qo'llash, bir necha monitor, macOS, ekrandagi kechikish
Ghostty bilan solishtirib.

**Ma'lum kamchiliklar:** boshqa diskdagi fayl savatga tushmaydi (xato chiqadi); panellar o'lchami o'zgarmaydi;
sozlama fayli yo'q; `rg` bo'lmasa qidiruv ishlamaydi; qidiruvdagi ko'rib chiqishda
sintaksis rangi yo'q; terminalda faqat bitta shell; menyudan ochilganda shell `PATH`i
olinmaydi.

## Repodan tashqarida
`~/.local/share/qalam/site` — Lua modullari (dastur o'zi yozadi) va parserlar
(`scripts/parsers.sh`). `~/.local/state/qalam` — undo, swap. O'chirilsa qayta yaratiladi,
faqat undo tarixi yo'qoladi.

## Ish kompyuteri (tekshirilgan)
- Linux, X11, KDE, 1920x1200, 60 Hz, Intel Arc (Meteor Lake), 22 CPU thread, 26 GB RAM
- Rust 1.96.0; `pkg-config`, `fontconfig`, `freetype2`, Vulkan bor
- nvim 0.13.0 (snap); LazyVim bor, lekin Qalam uni o'qimaydi; `basedpyright`, `ruff`, `vtsls`, `phpactor` bor
- Claude Code 2.1.358; `~/.config/github-copilot` bor, login ishlaydi
- Solishtirish uchun Ghostty va kitty bor; Neovide yo'q
- Ikkita Windows VM ~11 GB RAM oladi, swap band. O'lchov paytida yozib
  qo'yilsin, natijaga ta'sir qilishi mumkin.

## Uy kompyuteri
Mac. Boshqa ma'lumot yo'q (`qarorlar.md`, ochiq savollar).

## Jurnal
- 2026-12-25: talablar, arxitektura, AI va reja yozildi.
- 2026-12-25: 1-bosqich: renderer, nvim, terminal, klavishlar, o'lchov rejimi.
- 2026-12-25: yo'nalish o'zgardi: nvim yashirin yadro, pluginlarsiz, o'z interfeysimiz.
- 2026-12-25: `Space`dan keyingi tez klavishlar xatosi tuzatildi (navbat), menyu `Space ?`ga o'tdi.
- 2026-12-25: `Space b b` (oxirgi ikki fayl), tablarda `×` tugmasi.
- 2026-12-25: `:q` faqat faylni yopadi, `Ctrl+Q` chiqadi; o'chirish buferga tegmaydi.
- 2026-12-25: `dd` yana buferga tushadi; `Space w |`, `-`, `w` — bo'lish va aylanish.
- 2026-12-25: `Ctrl+H/J/K/L` olib tashlandi, o'rniga `Space w h/j/k/l`.
- 2026-12-25: Tab takliflari va keyingi tahrir (Copilot, pluginsiz), `Space u a`.
- 2026-12-25: `Space a e` (belgilab o'zgartirish), `Space n n` va panelda `n` (yangi fayl), Copilot serveri bo'sh turganda to'xtaydi.
- 2026-12-25: fayl panelida poyga tuzatildi: eskirgan ro'yxat kelganda amal boshqa faylga tushishi mumkin edi.
- 2026-12-25: Claude Code paneli (`Space a a`, `Space a s`, `Alt+3`), taklif diff'i, panelda `d` (savatga, tasdiq bilan). Kechikish: modul bilan va usiz p95 7,2–8,8 ms (farqi yo'q, mashina yuklangan edi).
