# VioPlay

เครื่องเล่นวิดีโอบน Windows เขียนด้วย Rust + Tauri + Svelte ใช้ libVLC เล่นภาพและเสียง

เฟสที่ 1 คือตัวเล่น ยังไม่มีหน้าหลัก และยังไม่มีห้องลับ

## สิ่งที่ต้องมี

- Rust (toolchain GNU พร้อม MinGW หรือ MSVC), Node.js
- libVLC 3 ใน `vendor/libvlc`: รัน `scripts/fetch-libvlc.ps1` (คัดลอกจากผลบิลด์ของ MyPlayer)
- ffmpeg ใน PATH (ใช้ตอนรันเทสต์เท่านั้น)

## บิลด์และรัน

```powershell
cd ui; npm install; npm run build; cd ..
cargo build --release
.\target\release\vioplay.exe            # หรือต่อท้ายด้วย path ของวิดีโอ
```

## เทสต์

```powershell
cargo test
cd ui; npm test; npm run check
```

## ปุ่มลัด

ใช้ได้ทั้งแป้นไทยและอังกฤษ

| ปุ่ม | ทำอะไร |
|---|---|
| Space | เล่น / หยุด |
| ← → | ข้าม 5 วินาที (ปรับได้ในตั้งค่า), กด Ctrl = 60 วินาที |
| ↑ ↓ หรือล้อเมาส์ | เสียง ±5 |
| ล้อเมาส์แนวนอน | ข้ามไปข้างหน้า / ย้อนกลับ |
| M | ปิดเสียง |
| F หรือดับเบิลคลิก | เต็มจอ (Esc ออก) |
| A / S | สลับเสียง / ซับ |
| [ ] = | ช้าลง / เร็วขึ้น / ความเร็วปกติ |
| N / P | ตอนถัดไป / ก่อนหน้า |
| Ctrl + O | เปิดไฟล์ |

ลากบนภาพเพื่อย้ายหน้าต่าง ลากไฟล์วิดีโอมาวางเพื่อเปิด

## ข้อมูลที่เก็บ

`%APPDATA%\VioPlay` มี `settings.json` (ค่าตั้ง), `player.json` (เสียง ความเร็ว ซับ รายการเล่น) และ `history.json` (ตำแหน่งที่ดูค้างไว้)
