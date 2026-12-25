# Arxitektura

## Asosiy g'oya
nvim matn, vim klavishlari, undo, LSP va treesitter uchun javob beradi. Tablar, fayl
paneli, qidiruv, menyu, kod tugatish oynasi, buyruq qatori va xabarlarni `src/ui/`
chizadi.

Neovim ham, terminal ham belgilar to'ri (grid). Shuning uchun **bitta renderer**
hamma panelni chizadi: har panel o'z holatidan `Scene`ga katak va belgilar qo'shadi.

```
 klaviatura ──> winit oynasi (asosiy thread) ──> fokusdagi panel
                      ^                            │         │
                      │ "yangi kadr kerak"         v         v
                 renderer (wgpu)             nvim --embed    PTY (shell, claude)
                      ^                            │         │
                      └── Ui (flush nusxasi) <── nvim thread   PTY thread (Term)
```

## Kutubxonalar
2026-12-25 da crates.io'dagi barqaror versiyalar:

| Vazifa | Crate |
|---|---|
| Oyna, klaviatura | `winit` 0.30.13 (0.31 hali beta) |
| GPU | `wgpu` 31.0.1: Linux'da Vulkan, Mac'da Metal |
| Shrift | `crossfont` 0.9.0: Linux'da FreeType, Mac'da Core Text |
| Terminal va PTY | `alacritty_terminal` 0.26.0 |
| MessagePack | `rmpv` 1.3.1 |
| Clipboard | `arboard` 3.7.0 |
| Emoji kengligi | `unicode-width` 0.2 (`alacritty_terminal` bilan birga keladi) |
| Sozlama | `toml`: hali qo'shilmagan, qiymatlar kodda |

`tokio` va `nvim-rs` olinmaydi: ikki-uch thread va kichik RPC qatlami yetadi.

## Neovim bilan aloqa
Manba: `:help ui`, `:help ui-startup`, `:help ui-linegrid` (nvim 0.13.0).

- `nvim --embed` (`--headless`siz) → `nvim_ui_attach(w, h, {rgb, ext_linegrid, ext_termcolors,
  ext_popupmenu, ext_cmdline, ext_messages})`. `-u NORC`, `NVIM_APPNAME=qalam`.
- Asosiy eventlar: `grid_resize`, `grid_line`, `grid_scroll`, `grid_clear`,
  `grid_cursor_goto`, `default_colors_set`, `hl_attr_define`, `mode_info_set`,
  `mode_change`, `flush`.
- **Kadr faqat `flush`dan keyin chiziladi.** Tezligi ekran chastotasi bilan
  cheklangan, lekin klavishga birinchi javob cheklovsiz darhol chiziladi.
- `ext_termcolors` yoqilgan: aks holda fonsiz temada nvim fonni qora deb yuboradi.
- `:restart` (nvim 0.13): yangi serverga socket orqali qayta ulanadi.
- Oyna yopilganda `:confirm qall` yuboriladi, saqlanmagan faylni nvim so'raydi.
- Notanish event va ortiqcha parametrlar e'tiborsiz qoldiriladi.
- Kiritish `nvim_input`, matn qo'yish `nvim_paste`, sichqoncha
  `nvim_input_mouse`, o'lcham `nvim_ui_try_resize`.
- `nvim_ui_attach`dan keyin kiritish darhol ishlashi shart: init paytida nvim
  savol berib kutib qolishi mumkin.
- `ext_multigrid` hozircha kerak emas.
- **Lua → UI:** `rpcnotify(0, "qalam", tur, ma'lumot)`: `state` (tablar, git, xatolar, boshlash sahifasi),
  `pick` (ro'yxat), `files`, `action`. `src/nvim/note.rs` o'qiydi.
- **UI → Lua:** `require('qalam.<modul>').<funksiya>(...)`. Menyudagi har bir funksiya
  borligini test tekshiradi.

### Qaysi nvim ishga tushadi
1. Sozlamadagi yo'l.
2. Linux: `/snap/nvim/current/usr/bin/nvim`,
   `VIMRUNTIME=/snap/nvim/current/usr/share/nvim/runtime` bilan. `--clean`
   holatida 9 ms, `/snap/bin/nvim` orqali ~80 ms (o'lchangan).
3. `PATH`dagi `nvim` (Mac'da Homebrew).

### Klavishlar navbati
`Space`dan keyingi klavish nvim'ga emas, Qalam'ga tegishli, lekin buni faqat nvim biladi
(rejim, yarim qolgan buyruq). Shuning uchun `Press::gate` klavishlaridan va `ui.run`
amallaridan keyin yangi klavishlar `App::held`da turadi va nvim'dan `ready` kelgach
tartib bilan taqsimlanadi. nvim tomoni: `keys.lua`dagi `gates` va `vim.on_key`. Amal savol
bersa navbat darhol ochiladi; 2 soniya javob bo'lmasa `Esc` uni bekor qiladi.

## Alohida threadlar
Fayl paneli (disk va `git status`) va qidiruv (`rg`, noaniq moslik) o'z threadida
ishlaydi, UI faqat tayyor ro'yxatni chizadi. Yangi so'z yozilsa ishlab turgan `rg`
to'xtatiladi; natija 300 ta bilan cheklangan.

## Klavishlar
Dastur juda kam klavish oladi, qolgani o'zgarishsiz nvim yoki terminalga ketadi.

| Amal | Linux | macOS |
|---|---|---|
| Editor / Terminal / Claude: ochish, o'tish, yashirish | `Alt+1/2/3` | `Cmd+1/2/3` |
| Terminal, xuddi shunday | `` Ctrl+` ``, `Ctrl+/` | `Cmd+/`, `` Ctrl+` ``, `Ctrl+/` |
| Yangi terminal | `Ctrl+Shift+T` | `Cmd+T` |
| Fokusdagi tab yoki panelni yopish | `Ctrl+Shift+W` | `Cmd+W` |
| Oldingi / keyingi tab (fayl yoki terminal) | `Ctrl+Shift+[` / `]` | `Cmd+Shift+[` / `]` |
| Nusxa / qo'yish | `Ctrl+Shift+C/V` | `Cmd+C/V` |
| Shrift o'lchami | `Ctrl+=` / `Ctrl+-` | `Cmd+=` / `Cmd+-` |

Tahrirlash klavishlari `nvim/lua/qalam/keys.lua`da, `Space` menyusi `src/ui/menu.rs`da;
ikkalasi LazyVim odatlariga yaqin. `jk` → `Esc`.

## Linux va macOS farqlari (`src/platform/`)
- **Muhit o'zgaruvchilari.** Dock yoki menyudan ochilgan dastur shell `PATH`ini
  olmaydi; natijada `node`, LSP va `claude` topilmaydi. Login shell'dan olinadi.
- **Retina.** Scale factor va uning oynani boshqa ekranga olganda o'zgarishi.
- **Option tugmasi.** Mac'da maxsus belgi yozadi; Alt sifatida ishlashi sozlanadi.
- **Paket.** Mac'da `.app`. Har kompyuterda o'zida build qilinadi, shunda imzo
  va notarizatsiya hozircha kerak emas.
- **Tizim kutubxonasi.** Linux'da `libxkbcommon-x11.so.0` ish vaqtida kerak
  (ish kompyuterida bor).

## Papkalar
```
src/main.rs       ishga tushish
src/app.rs        oyna, fokus, klavish va sichqonchani taqsimlash
src/layout.rs     oynani qismlarga bo'lish
src/ui/           boshlash sahifasi, tablar, holat qatori, fayl paneli, qidiruv, menyu, xabarlar
src/render/       wgpu, glyph atlas, shader, ramka belgilari
src/paint.rs      bitta katak, chiziqlar va kursor
src/font.rs       shrift va fallback
src/keys.rs       klavish -> nvim yozuvi yoki terminal baytlari
src/clipboard.rs  clipboard threadi
src/theme.rs      ranglar
src/perf.rs       o'lchov rejimi
src/nvim/         jarayon, RPC, redraw eventlari
src/term/         PTY va alacritty_terminal
src/platform/     Linux va macOS farqlari
src/config.rs     TOML sozlama (hali yo'q)
nvim/             Lua modullari, tema, treesitter so'rovlari (dastur ichiga joylanadi)
```

## Ko'rinish
Boshlang'ich qiymatlar foydalanuvchining Ghostty sozlamasidan: "Samarqand"
ranglari (fon `#10131f`, matn `#d6dbee`, kursor `#e8b55a`), JetBrainsMono Nerd
Font 12.5, shaffoflik 0.88. Kod ranglari `nvim/colors/samarqand.lua`da.
