# Talablar

## Muammo
VS Code, Cursor va boshqa editorlar foydalanuvchiga sekin tuyuladi, ko'p RAM
oladi va qo'shimchalar bilan yanada sekinlashadi. Cursor'ning birinchi
versiyalari yoqardi, lekin u agentlar platformasiga aylanib ketdi.

## Foydalanuvchi
- Neovim'ni asosiy darajada ishlatadi: kod o'qish, tez yurish, tahrirlash.
- Hamma narsani klaviatura bilan boshqaradi.
- Tillar: Python, PHP, TypeScript.
- Ishda Linux (X11, KDE), uyda Mac.

## Kerak
1. Vim klavishlari va odatdagi shortcutlar, lekin o'z interfeysimiz bilan va
   pluginlarsiz (2026-12-25 da o'zgardi, `qarorlar.md` #14).
2. Shu oynaning o'zida terminal.
3. Terminalda Claude Code: belgilangan kodni ko'radi, o'zgarishlari diff bo'lib
   chiqadi, foydalanuvchi qabul yoki rad qiladi.
4. `Tab` bilan kod tugatish (eski Cursor Tab uslubida).
5. `Ctrl+K`: kodni belgilab, nima qilishni yozish.
6. Sodda va chiroyli ko'rinish.
7. Linux va macOS'da bir xil ishlashi.

## Kerak emas
Agentlar paneli, plugin do'koni, sozlamalar oynasi, debugger UI, Windows,
Wayland'ga maxsus ish (ishlasa yaxshi, lekin sinalmaydi).

## Byudjet

| Ko'rsatkich | Maqsad | O'lchandi (2026-12-25, Linux) |
|---|---|---|
| RAM: Qalam + nvim + bitta terminal, LSP va Claude'siz | < 150 MB | ~81 MB PSS |
| Bo'sh turganda CPU | ~0% | 0 tick / 10 s |
| Tugma bosilishi → kadr GPU'ga topshirilishi, p95 | < 8 ms | 7,1–8,0 ms (chegarada) |
| Ishga tushish → birinchi kadr | < 200 ms | 79–86 ms; Mac'da 158–181 ms |
| Yozish kechikishi Ghostty + nvim'ga nisbatan | yomon emas | o'lchanmagan |

Kechikishning p50 qiymati ~4,5 ms. Undan nvim javobi p50 1,6 ms, p95 4,1 ms; kadr chizish
p50 2,8 ms. Virtual ekranda (GPU'siz) `QALAM_PERF=bench` bilan, Python faylda o'lchangan.

RAM tarkibi (haqiqiy ekran): Qalam 58, nvim 17, terminal paneli va zsh ~6 MB (oxirgisi
1-bosqichda o'lchangan). GPU buferlari PSS'ga kirmaydi: yana ~63 MB, Intel'da bu ham
umumiy RAM'dan.
Solishtirish uchun Ghostty + nvim: 138 MB PSS va 38 MB GPU.

RAM Linux'da PSS bilan o'lchanadi (RSS umumiy kutubxonalarni ikki marta sanaydi).

LSP serverlar, Copilot serveri va `claude` bu byudjetga kirmaydi: ular alohida
jarayonlar va har qanday editorda shuncha xotira oladi. TypeScript serveri katta
loyihada 1 GB dan oshishi mumkin; kerak bo'lsa limit qo'yiladi.
