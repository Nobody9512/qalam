# Qarorlar

| # | Qaror | Sabab | Rad etilgani |
|---|---|---|---|
| 1 | Neovim'ni ichiga olamiz (LazyVim qismi #14 bilan bekor) | Vim klavishlari, undo, LSP tayyor | O'z editor yadromiz: oylab ish, vim to'liq chiqmaydi |
| 2 | Rust, native | Kam RAM, webview yo'q | Electron, Tauri |
| 3 | O'z oynamiz | Terminal va Claude paneli bitta native oynada, ko'rinish o'zimizniki | Neovide fork (MIT): Skia, terminali faqat nvim'ning `:terminal`i |
| 4 | `wgpu` | Mac'da Metal; OpenGL Apple'da 10.14 dan beri eskirgan | `glutin` + OpenGL: Alacritty yo'li, RAM muammosi chiqsa zaxira |
| 5 | `crossfont` | Alacritty'da ishlatiladi, ikkala OS'ning o'z shrift tizimi | `cosmic-text`: imkoniyati ko'p, lekin bizga ortiqcha |
| 6 | `tokio`siz | Ikki-uch thread yetadi | `nvim-rs` |
| 7 | ~~IDE protokoli `claudecode.nvim`dan~~ #14 bilan bekor | Pluginlarsiz | — |
| 8 | Ligaturalar yo'q | `crossfont` alohida belgilarni chizadi | Keyin qayta ko'riladi |
| 9 | AI'dan oldin macOS | Platforma xatosi erta topiladi | Mac'ni oxiriga qoldirish |
| 10 | `wgpu` qoladi | O'lchandi: bo'sh oyna 62–68 MB PSS, byudjetga sig'adi | OpenGL'ga o'tish |
| 11 | `Mailbox` va o'z kadr cheklovimiz | `Fifo` UI threadni vsync'gacha kutdiradi; klavish javobi cheklovsiz: p95 17,8 → 7,4–8,1 ms | Hamma kadrga bir xil cheklov |
| 12 | Kursor miltillamaydi | Miltillash uchun bo'sh turganda ham kadr chizish kerak | Ghostty'dagi `cursor-style-blink` |
| 13 | Ramka va blok belgilarini o'zimiz chizamiz | Qator oralig'i 1.12 da shriftnikilar uzilib qoladi | Shriftga qoldirish |
| 14 | nvim — yashirin yadro, pluginlarsiz; ko'rinadigan hamma narsa o'zimizniki | Foydalanuvchi qarori (2026-12-25): 1-bosqich "oddiy neovim" bo'lib qoldi | LazyVim'ni saqlash; o'z matn yadromiz (oylab ish) |
| 15 | Lua modullari dastur ichida, ishga tushganda `~/.local/share/qalam/site`ga yoziladi | Bitta fayl tarqatiladi, versiyalar farqlanmaydi | Alohida nvim sozlamasi |
| 16 | Parserlar `scripts/parsers.sh` bilan yig'iladi, so'rovlar repoda (`nvim/queries`) | nvim ichida Python, PHP, TS, Go parserlari yo'q | `nvim-treesitter` plugini |
| 17 | ~~Fayl paneli o'chirishni bilmaydi~~ #27 bilan bekor | — | — |
| 18 | `Space`, `Ctrl+P` va amallardan keyin klavishlar nvim javobigacha navbatda turadi | nvim band bo'lsa `Space x x` matndan harf o'chirardi | Rejimni UI'da taxmin qilish: `i` dan keyingi `Space` xato ketadi |
| 19 | Menyu ro'yxati faqat `Space ?` bilan, bosilgan klavishlar holat qatorida | Foydalanuvchi qarori: tez ishlaganda xalaqit beradi | which-key kabi o'zi chiqishi |
| 20 | `:q`, `:wq`, `:x`, `ZZ` faylni yopadi, dasturni emas; chiqish `Ctrl+Q` | Foydalanuvchi qarori: tasodifan butun oyna yopilardi | `QuitPre`: u yopilishni to'xtata olmaydi |
| 21 | O'chirish va almashtirib qo'yish buferga yozmaydi; kesib olish `Ctrl+X`. Istisno: `dd` buferga tushadi | Foydalanuvchi qarori: buferda nusxa olingan matn turishi kerak. Narxi: `xp` odati ishlamaydi | nvim'ning odatdagi xatti-harakati |
| 22 | Oynalar orasida yurish `Space w h/j/k/l/w`; `Ctrl+H/J/K/L` olinmaydi | Foydalanuvchi `Ctrl`li birikmalarni tizimda ishlatadi | LazyVim'dagi `Ctrl+H/J/K/L` |
| 23 | Tab takliflari Copilot'dan, server bilan o'zimiz gaplashamiz (`ai.lua`) | Foydalanuvchiga Copilot yoqadi, plugini yoqmagan. nvim'ning `inline_completion` moduli har safar 200 ms kutadi va keyingi tahrirni bilmaydi | Mercury (2026-12-28 dan keyin yopiladi), Codestral (keyingi tahrir yo'q), lokal model (RAM) |
| 24 | Copilot serveri birinchi yozishda ishga tushadi, `Space u a` to'xtatadi | 270–360 MB RAM oladi: faqat o'qiyotganda kerak emas | Dastur bilan birga ishga tushirish |
| 25 | Copilot serveri 10 daqiqa so'rov bo'lmasa to'xtaydi | Xotira serverning o'z JS kodiga ketadi: rasmiy dastur 235–334 MB, Node'da 230–250 MB, V8 va malloc sozlamalari barqaror natija bermadi | O'zimiz Rust'da yozish (foydalanuvchi qarori: rasmiy server qoladi). Manba ochiq (`microsoft/vscode-copilot-chat`, MIT), lekin norasmiy mijozga ruxsat topilmadi, hisob cheklanishi mumkin |
| 27 | Panelda `d` savatga tashlaydi, faqat `h` tasdiqlaydi | Foydalanuvchi so'ragan; savatdan qaytarsa bo'ladi. Saqlanmagan matni bor tab ochiq qoladi | Butunlay o'chirish; boshqa diskdagi fayl (xato chiqadi) |
| 28 | Claude paneli `--permission-mode default` bilan ochiladi | Foydalanuvchi sozlamasi `auto`: unda Claude diff'siz yozadi, 3-bosqich sharti buziladi | Foydalanuvchi sozlamasiga qoldirish |
| 29 | IDE serveri Lua'da (`vim.uv`), SHA-1 va kadrlash o'zimizniki | Fayl, belgilash va diagnostika nvim'da; dependency qo'shilmaydi | Rust'da `tungstenite` |
| 26 | `Space a e` — `claude -p`, `rewrite.lua`; matn faqat `Enter`dan keyin o'zgaradi | Alohida kalit kerak emas; jarayon ko'rsatma yozilayotganda ishga tushadi (birinchi so'z 0,5–0,8 s, sovuq holda 0,7–0,9 s) | To'g'ridan-to'g'ri API |
| 30 | Mac'da kontent sarlavha qatori ostigacha cho'ziladi, uning fonini o'zimiz to'liq rangda chizamiz; balandligi AppKit'dan (`objc2-app-kit`, winit bilan bir xil versiya) | Shaffof oynada tizim u yerni chizmaydi: orqadagi oyna ko'rinib, ushlanadigan joy bilinmasdi | Oynaga fon rangi berish (butun shaffoflik yo'qoladi); qat'iy 28 pt (macOS versiyasiga qarab o'zgaradi) |
| 31 | Boshlash sahifasi `src/ui/start.rs`da chiziladi, faqat bo'sh nomsiz bufer turganda; harf klavishlari olinmaydi, faqat `1`–`5` | Foydalanuvchi so'ragan. nvim matniga tegmaydi, `i` bosilsa oddiy bufer; animatsiya yo'q, bo'sh turganda kadr chizilmaydi | Buferga yozish (dashboard pluginlari kabi); `f`, `r` kabi harflar (vim odatini buzadi) |
| 32 | Mac'da oyna yashirin yaratilib, kattalashtirilgach ko'rsatiladi; shrift variantlari uslub nomi bilan (`Bold`) olinadi | O'lchandi: ko'rinib turgan oynaning animatsiyasi ~350 ms, nomsiz qidiruv ~55 ms | Oyna o'lchamini o'zimiz hisoblash (tizimning "zoom" holati yo'qoladi) |
| 33 | Terminal tablari doim ko'rinadi, `×` tugmasi yo'q; ko'rinmayotgan terminal kadr chizdirmaydi | Foydalanuvchi ikkinchi terminalni qanday ochishni topolmagan: `+` ko'rinib turishi kerak. `×` ishlab turgan serverni tasodifan o'ldirardi | Bitta terminalda qatorni yashirish; terminalni yonma-yon bo'lish |
| 34 | Klavish ma'nosi hamma panelda bir xil: raqam — ochish, o'tish, yashirish; `Cmd+W` — yopish; `Cmd+Shift+[` `]` — tablar. Band terminal ikkinchi bosishda yopiladi (`tcgetpgrp`, `rustix`) | Foydalanuvchi qarori: ochish bir xil, yopish boshqacha edi. Mac terminallari va brauzerlardagi odat | Har panelga alohida klavish; tasdiqlash oynasi (ortiqcha qadam) |
| 35 | Qalam bilmaydigan `Cmd` (`Super`) birikmasi hech narsa yozmaydi; faqat kitty protokolini so'ragan dasturga boradi | nvim tanimagan `<D-x>`ni oddiy `x` deb bajaradi: `Cmd+/` qidiruvni ochar, `Cmd+X` harf o'chirardi | Har birikmani alohida to'sish |

## Halol e'tiroz
Neovide + `claudecode.nvim` + `sidekick.nvim` bugunoq talablarning katta qismini
beradi, kod yozmasdan. Qalam shundan sezilarli yaxshi bo'lsagina davom etadi;
1-bosqich oxiridagi solishtirish shuning uchun.

## Ochiq savollar
1. **Mac:** Apple Silicon yoki Intel? macOS versiyasi? U yerda Neovim va LazyVim
   bormi?
2. ~~Kodni ikki kompyuterda yurgizish~~ — GitHub'dagi ommaviy repo.
3. **Copilot tarifi:** Free yoki Pro? 4-bosqichgacha kerak.
4. ~~nvim sozlamasi~~ — #14 bilan hal bo'ldi.
5. **Nom:** "Qalam" qoladimi?

1-bosqichni boshlash uchun bularning hech biri kerak emas.
