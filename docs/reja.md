# Reja

Vaqtlar — AI ishining taxmini, kafolat emas. Foydalanuvchining sinovi alohida.

## 1-bosqich — Oyna, nvim, terminal (1–2 soat)
1. **Sinov:** `wgpu` bilan bo'sh oyna va matn to'ri; RAM o'lchanadi. Byudjetning
   katta qismini yesa, OpenGL'ga (`glutin`) o'tish shu yerda hal qilinadi.
2. nvim: RPC, grid, ranglar, kursor, kiritish, o'lcham o'zgarishi.
3. Terminal paneli: PTY, ranglar, scrollback, nusxa olish.
4. Fokus va panellar klavishlari.
5. O'lchov rejimi: tugmadan kadrgacha vaqt.

**Tayyor, agar:** LazyVim to'liq ochilsa; `jk`, `<leader>` menyusi, LSP va
qidiruv ishlasa; terminalda `claude`, `htop`, `git log` to'g'ri chiqsa;
`talablar.md` raqamlari o'lchangan bo'lsa.

**To'xtash nuqtasi:** Ghostty + nvim va Neovide bilan solishtiriladi. Sezilarli
foyda bo'lmasa, loyiha to'xtatiladi va AI qismi mavjud nvim'ga qo'yiladi.

**Natija (2026-12-25):** bosqich tugadi, foydalanuvchi "oddiy neovim bo'lib qolgan"
dedi va yo'nalishni o'zgartirdi. Shundan 1b-bosqich chiqdi.

## 1b-bosqich — O'z interfeysimiz
nvim yashirin yadro, pluginlar yo'q. Fayl paneli va tablar, tez qidiruv, kod tugatish va
xatolar, git belgilari va diff.

**Tayyor, agar:** to'rttala qism ishlasa va `talablar.md` byudjeti buzilmasa.

## 2-bosqich — macOS (30–60 daqiqa va Mac'da sinov)
Build, `.app`, `Cmd` klavishlari, Retina, `PATH`.

Linux'dan Mac versiyasini ishga tushirib tekshirib bo'lmaydi: bu bosqich **Mac'da
ochilgan Claude Code sessiyasida** bajariladi. AI qismidan oldin turadi, chunki
renderer xatosini erta topish arzonroq.

**Tayyor, agar:** 1-bosqich shartlari Mac'da ham bajarilsa.

## 3-bosqich — Claude Code (30–60 daqiqa)
IDE protokoli (o'zimiz yozamiz, `qarorlar.md` #14), Claude paneli, belgilangan kodni yuborish, diff qabul va rad. **Tayyor** (Linux).

**Tayyor, agar:** Claude taklif qilgan o'zgarish faylga yozilishidan oldin diff
bo'lib ko'rinsa va rad etilganda fayl o'zgarmasa.

## 4-bosqich — Tab va belgilab so'rash
Copilot takliflari va keyingi tahrir va belgilab so'rash (`Space a e`) **tayyor**.

**Tayyor, agar:** taklif kutilayotganda yozish sekinlashmasa va internet
yo'qligida editor odatdagidek ishlasa.

## 5-bosqich — Ko'rinish (45–90 daqiqa)
Sozlama fayli, ikonka, Linux desktop fayli. Tablar va fayl paneli 1b-bosqichda bo'ldi.

## Keyin
Kundalik ishlatish va xatolarni tuzatish: bir necha hafta. Bu davrda eski muhit
zaxirada turadi.

Jami: taxminan 3,5–7 soat AI ishi.
