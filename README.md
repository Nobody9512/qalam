# Qalam

Tez va yengil kod editori (Linux va macOS): editor, terminal va Claude Code bitta
oynada. Ichida Neovim yadrosi ishlaydi, lekin pluginlarsiz: fayl paneli, tablar,
qidiruv, menyu va kod tugatish oynasi Qalam'ning o'ziniki.

Holati: Linux'da ishlaydi. macOS'da ishga tushadi, hali to'liq sinalmagan.

## O'rnatish
Kerak: Rust, C kompilyator, `git`, `rg` (ripgrep), nvim 0.13, Nerd Font (JetBrainsMono).

```
scripts/parsers.sh                 # bir marta: sintaksis parserlari
cargo run --release -- papka       # yoki fayl
```

Til serverlari `PATH`dan, keyin `~/.local/share/nvim/mason/bin`dan olinadi:
`basedpyright`, `ruff`, `vtsls`, `phpactor`, `gopls`. `~/.config/nvim` o'qilmaydi.

## Klavishlar
Vim klavishlari odatdagidek, `jk` — `Esc`. Mac'da `Alt` o'rniga `Cmd`.

| Klavish | Amal |
|---|---|
| `Space ?` | Hamma amallar ro'yxati (`Space g ?` — faqat git va h.k.) |
| `Space Space`, `Space /` | Fayl topish, matn qidirish |
| `Space e` | Fayl paneli: `j/k/h/l`, `Enter`, `n` yangi, `r` nomini o'zgartirish, `d` savatga (so'raydi: `h` — ha) |
| `1`–`5` | Boshlash sahifasida: oxirgi fayllar |
| `Space n n` | Yangi fayl, joriy fayl yonida; oxiri `/` bo'lsa papka |
| `Space b b` | Oxirgi ikki fayl orasida almashish |
| `Shift+H/L`, `Space ,` | Yonidagi tab, ochiq fayllar ro'yxati |
| `Space b d` | Tabni yopish; sichqonchada `×` yoki o'rta tugma |
| `gd`, `gr`, `K` | Ta'rif, ishlatilgan joylar, hujjat |
| `Space c a/r/f` | Tuzatish, nomini o'zgartirish, formatlash |
| `]h` `[h`, `Space g d` | Git o'zgarishlari orasida yurish, diff |
| `Space w \|`, `Space w -` | Oynani o'ngga yoki pastga bo'lish; `Space w d` yopadi |
| `Space w h/j/k/l`, `Space w w` | Oynalar, fayl paneli va terminalga o'tish; navbat bilan aylanish |
| `Alt+1`, `Alt+2`, `Alt+3` | Editor, terminal, Claude paneli: ochadi yoki o'tadi; o'sha panelda turib bosilsa yashiradi. Terminal uchun `Cmd+/` (Linux: `Ctrl+/`) va `` Ctrl+` `` ham |
| `Cmd+T` (Linux: `Ctrl+Shift+T`) | Yangi terminal; sichqonchada `+` |
| `Cmd+W` (Linux: `Ctrl+Shift+W`) | Turgan joyni yopish: terminal tabi, fayl tabi yoki panel. Dastur ishlayotgan bo'lsa ikki marta |
| `Cmd+Shift+[` `]` (Linux: `Ctrl+Shift+[` `]`) | Oldingi, keyingi tab: fayllar yoki terminallar |
| `Space a a` | Claude Code paneli |
| `Space a s` | Belgilangan qatorlarni (yoki butun faylni) Claude'ga yuborish |
| `Tab` | AI taklifini yoki keyingi tahrirni qabul qilish; uzoqdagi tahrirga avval sakraydi |
| `Space a e` | Belgilangan kodni (yoki joriy qatorni) ko'rsatma bilan o'zgartirish: `Enter` qabul, `Esc` rad |
| `Space u a` | AI takliflarini o'chirish va yoqish |
| `Ctrl+S` | Saqlash |
| `:q`, `:wq`, `:q!` | Faqat shu faylni yopish: so'rab, saqlab, saqlamay |
| `Ctrl+Q` yoki `:qa` | Dasturdan chiqish |
| `y`, `Ctrl+X` (belgilab), `p` | Nusxa olish, kesib olish, qo'yish |

`dd` qatorni buferga oladi, `p` bilan ko'chirish mumkin. Boshqa o'chirishlar (belgilab `d`,
`dw`, `c`, `x`, `s`) va belgilangan joy ustiga `p` buferga tegmaydi.

## AI takliflari
GitHub Copilot hisobi va `copilot-language-server` kerak (`npm install -g
@github/copilot-language-server`; `copilot.lua` yuklab olgani ham topiladi). Yozilayotgan kod
GitHub serveriga yuboriladi. `.env`, kalit va parol fayllari serverga ochilmaydi.

`Space a e` o'rnatilgan `claude` (Claude Code) orqali ishlaydi: belgilangan joy va uning
atrofidagi kod Anthropic serveriga yuboriladi.

### Claude Code paneli
Claude ochiq fayl va belgilangan joyni ko'rib turadi. O'zgartirmoqchi bo'lsa, taklif `✻` belgili
tabda diff bo'lib chiqadi: `Enter` qabul, `Esc` rad, `]h` / `[h` o'zgarishlar orasida. Javobni Claude
panelining o'zida bersa ham bo'ladi. Fayl faqat qabul qilingandan keyin yoziladi.

Panel doim so'raydigan rejimda ochiladi. `Shift+Tab` bilan auto rejimga o'tilsa, Claude so'ramasdan
yozadi va diff chiqmaydi. Maxfiy fayllar (`.env`, kalitlar) editordan yuborilmaydi, lekin Claude'ning
o'zi loyihadagi fayllarni o'qiy oladi.

## Hujjatlar
- [Talablar](docs/talablar.md)
- [Arxitektura](docs/arxitektura.md)
- [AI qismi](docs/ai.md)
- [Reja](docs/reja.md)
- [Qarorlar va ochiq savollar](docs/qarorlar.md)
- [Joriy holat](docs/STATUS.md)

## Litsenziya
MIT (`LICENSE`). `nvim/queries` ichidagi sintaksis qoidalari `nvim-treesitter` loyihasidan,
Apache-2.0 (`nvim/queries/LICENSE`).
