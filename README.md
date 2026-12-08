# BiciAI — Bici de ecran pentru motivat AI-ul

O aplicație desktop ultra-ușoară în **Rust** (Win32 nativ, fără Electron / WebView2, ~0% CPU în repaus) care adaugă un bici animat cu fizică reală pe ecran.

## Funcționalități

- **Bici cu fizică reală (Verlet rope)** în **Mod Bici**: biciul atârnă și se mișcă natural după cursor, iar o mișcare rapidă sau un click declanșează pocnetul supersonic.
- **Lovituri cinematice la comandă**: apasă butonul **Bici!** sau combinația globală `Ctrl+Alt+B` oriunde lucrezi (peste IDE, browser sau chat-ul AI).
- **Mod Auto / Turbo**: biciuiește periodic automat ecranul cât timp AI-ul gândește (`Auto` la 2.6s, `Turbo` la 1.0s).
- **3 stiluri vizuale**:
  - **Piele Clasică** (piele împletită, accente din alamă, scântei aurii)
  - **Cyber Neon** (plasmă cyan-violet cu halou neon)
  - **Foc Infernal** (jăratic incandescent și scântei de foc)
- **Sunet procedural realist**: pocnetul biciului este sintetizat direct în memorie în Rust (4 variații, fără fișiere `.wav` externe și fără thread-uri audio în fundal).
- **Panou plutitor modern (glassmorphic)** + **System Tray**: poate fi mutat oriunde pe ecran sau ascuns în tray.
- **Consum minim**: un singur executabil nativ, fără dependențe externe; în repaus timer-ul de randare se oprește complet (**0% CPU**).

## Scurtături globale

| Combinație | Acțiune |
| --- | --- |
| `Ctrl + Alt + B` | Biciuiește instant la poziția cursorului |
| `Ctrl + Alt + M` | Pornește / oprește **Mod Bici** interactiv (`Esc` sau click-dreapta pt. ieșire) |
| `Ctrl + Alt + A` | Schimbă modul **Auto / Turbo / Oprit** |
| `Ctrl + Alt + T` | Schimbă tema vizuală |
| `Ctrl + Alt + H` | Afișează / ascunde panoul plutitor |

## Compilare și rulare

```powershell
cd C:\BiciAI
cargo build --release
.\target\release\bici-ai.exe
```
